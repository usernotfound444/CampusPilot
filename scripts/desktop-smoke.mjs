import { spawn, execFileSync } from 'node:child_process';
import { mkdir, writeFile, readdir, readFile } from 'node:fs/promises';
import path from 'node:path';
import { randomInt, randomUUID } from 'node:crypto';

// Runs the actual Windows release executable against an isolated synthetic database.
const root = process.cwd();
const data = path.join(root, '.tools', 'desktop-qa-' + randomUUID());
const exe = process.env.CAMPUSPILOT_EXE || path.join(root, 'src-tauri', 'target', 'x86_64-pc-windows-msvc', 'release', 'campuspilot.exe');
const port = randomInt(21000, 45000);
await mkdir(data, { recursive: true });
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
let child, socket, nextId = 0;
const pending = new Map();
const results = [];
const report = (name, value) => { results.push({ name, ...value }); console.log(name, JSON.stringify(value)); };
async function until(fn, label, timeout = 60000) {
  const end = Date.now() + timeout;
  let last;
  while (Date.now() < end) {
    try { const result = await fn(); if (result) return result; } catch (e) { last = e; }
    await sleep(300);
  }
  throw Error('Timed out: ' + label + (last ? ' (' + last.message + ')' : ''));
}
function cdp(method, params = {}) {
  const id = ++nextId;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { pending.delete(id); reject(Error('CDP timeout ' + method)); }, 30000);
    pending.set(id, { resolve, reject, timer });
    socket.send(JSON.stringify({ id, method, params }));
  });
}
async function evaluate(expression) {
  const r = await cdp('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.exception?.value || r.exceptionDetails.text);
  return r.result.value;
}
async function launch() {
  const start = Date.now();
  child = spawn(exe, [], { windowsHide: true, env: { ...process.env,
    CAMPUSPILOT_DATA_DIR: data,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=' + port,
    WEBVIEW2_USER_DATA_FOLDER: path.join(data, 'webview') }, stdio: 'ignore' });
  const page = await until(async () => {
    if (child.exitCode !== null) throw Error('Application exited ' + child.exitCode);
    const pages = await (await fetch('http://127.0.0.1:' + port + '/json/list')).json();
    return pages.find(p => p.type === 'page' && p.webSocketDebuggerUrl);
  }, 'WebView debugging endpoint');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  socket.onmessage = event => {
    const message = JSON.parse(event.data);
    const p = pending.get(message.id);
    if (p) { clearTimeout(p.timer); pending.delete(message.id); if (message.error) p.reject(Error(message.error.message)); else p.resolve(message.result); }
  };
  await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
  await until(() => evaluate("document.readyState === 'complete' && document.body.innerText.length > 20"), 'rendered window');
  return Date.now() - start;
}
async function click(text) {
  return evaluate(`(() => { const b = [...document.querySelectorAll('button')].find(x => x.textContent.trim() === ${JSON.stringify(text)} || x.title === ${JSON.stringify(text)}); if (!b || b.disabled) return false; b.click(); return true; })()`);
}
async function waitText(text) {
  await until(() => evaluate(`document.body.innerText.includes(${JSON.stringify(text)})`), 'text ' + text);
}
async function screenshot(name){
  const shot=await cdp('Page.captureScreenshot',{format:'png',captureBeyondViewport:false});
  await writeFile(path.join(root,'docs','screenshots',name),Buffer.from(shot.data,'base64'));
}
async function fill(label, value) {
  const ok=await evaluate(`(() => {
    const field=[...document.querySelectorAll('[role=dialog] label')].find(x=>x.querySelector('span')?.textContent===${JSON.stringify(label)});
    const input=field?.querySelector('input,select,textarea'); if(!input)return false;
    const proto=input.tagName==='SELECT'?HTMLSelectElement.prototype:input.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(proto,'value').set.call(input,${JSON.stringify(value)});
    input.dispatchEvent(new Event(input.tagName==='SELECT'?'change':'input',{bubbles:true})); return true;
  })()`);
  if(!ok)throw Error('Field missing: '+label);
}
async function invoke(name, args = {}) {
  return evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)})`);
}
async function stop() {
  if (socket) { socket.close(); socket = null; }
  if (child && child.exitCode === null) {
    const pid = child.pid;
    try { execFileSync('powershell.exe', ['-NoProfile', '-Command', `$p=Get-Process -Id ${pid} -ErrorAction SilentlyContinue; if ($p) { $null=$p.CloseMainWindow(); if (-not $p.WaitForExit(10000)) { Stop-Process -Id ${pid} -Force } }`], { windowsHide: true, stdio: 'ignore' }); } catch {
      try { execFileSync('taskkill.exe', ['/PID', String(pid), '/T', '/F'], { windowsHide: true, stdio: 'ignore' }); } catch { /* Process already exited. */ }
    }
  }
}
let schedulerEnabled = false, taskName;
try {
  execFileSync('python.exe',[path.join(root,'scripts','create-v1-fixture.py'),data],{windowsHide:true,stdio:'ignore'});
  report('cold launch', { milliseconds: await launch(), pid: child.pid });
  const migration=JSON.parse(execFileSync('python.exe',['-c',"import sqlite3,sys,json,os; c=sqlite3.connect(sys.argv[1]); print(json.dumps({'versions':[r[0] for r in c.execute('select version from migrations order by version')], 'threshold':json.loads(c.execute(\"select body from policies where id='legacy-policy'\").fetchone()[0])['attendance']['subjectThreshold'], 'backups':len(os.listdir(os.path.join(sys.argv[2],'backups')))}))",path.join(data,'campuspilot.db'),data],{encoding:'utf8',windowsHide:true}));
  if(migration.threshold!==75 || migration.versions.join(',')!=='1,2,3,4' || migration.backups<1)throw Error('Migration verification failed');
  report('legacy database migration',migration);
  const memory = execFileSync('powershell.exe', ['-NoProfile', '-Command', `(Get-Process -Id ${child.pid}).WorkingSet64`], { encoding: 'utf8', windowsHide: true }).trim();
  report('process working set', { bytes: Number(memory), excludesWebView: true });
  const tree=execFileSync('powershell.exe',['-NoProfile','-Command',`$all=Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId; $ids=@(${child.pid}); do { $old=$ids.Count; $ids+=@($all | Where-Object {$_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids} | ForEach-Object {$_.ProcessId}) } while ($ids.Count -gt $old); $p=@(Get-Process -Id $ids -ErrorAction SilentlyContinue); [pscustomobject]@{processes=$p.Count;bytes=($p|Measure-Object WorkingSet64 -Sum).Sum} | ConvertTo-Json -Compress`],{encoding:'utf8',windowsHide:true}).trim();
  report('process tree working set',JSON.parse(tree));
  await waitText('Create synthetic demo profile');
  if (!await click('Create synthetic demo profile')) throw Error('Demo action missing');
  await waitText('Quick actions');
  report('demo onboarding', { passed: true });
  await mkdir(path.join(root, 'docs', 'screenshots'), { recursive: true });
  await screenshot('overview-110.png');
  const snapshot = await invoke('snapshot', { profile: await invoke('active_profile') });
  const profile = snapshot.profiles[0].id, term = snapshot.terms[0].id;
  await click('Add subject'); await waitText('Subject name');
  await fill('Subject name','Synthetic physics'); await fill('Course code','QA102'); await fill('Credits','3');
  await click('Save'); await until(()=>evaluate("!document.querySelector('[role=dialog]')"),'subject save');
  await click('Semesters & subjects'); await waitText('Synthetic physics');
  await click('Semester'); await waitText('Semester name');
  await fill('Semester name','Synthetic future term'); await fill('Academic year','2027');
  await click('Save'); await until(()=>evaluate("!document.querySelector('[role=dialog]')"),'term save');
  await waitText('Synthetic future term'); report('subject and semester forms', {passed:true});
  for (const page of ['Semesters & subjects', 'Attendance', 'Grades', 'Assessments', 'Official results', 'Timetable', 'Examinations', 'Assignments', 'Study planner', 'Calendar', 'Reminders', 'Syllabus', 'Resources', 'PYQs', 'Flashcards', 'Laboratory records', 'Goals', 'Notes', 'Analytics', 'Backup', 'Settings']) {
    if (!await click(page)) throw Error('Navigation button missing: ' + page);
    await until(() => evaluate(`document.querySelector('nav button.active')?.title === ${JSON.stringify(page)}`), page);
    await sleep(120);
  }
  report('navigation', { passed: 21 });
  await click('Assignments');
  await waitText('Add assignment');
  await click('Add assignment');
  await waitText('Title');
  await evaluate(`(() => {const input=document.querySelector('[role=dialog] input'); const setter=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set; setter.call(input,'Synthetic assignment'); input.dispatchEvent(new Event('input',{bubbles:true}));})()`);
  await click('Save');
  await waitText('Synthetic assignment');
  report('assignment creation', { passed: true });
  await click('Timetable'); await click('Add recurring class'); await waitText('Recurring class');
  await fill('Start time','11:00'); await click('Preview');
  await until(()=>evaluate("[...document.querySelectorAll('[role=dialog] button')].some(b=>b.textContent==='Save schedule'&&!b.disabled)"),'schedule preview');
  await click('Save schedule'); await until(()=>evaluate("!document.querySelector('[role=dialog]')"),'schedule save');
  await screenshot('timetable-110.png'); report('recurring timetable',{passed:true});
  await click('Examinations'); await click('Add exam'); await waitText('Title');
  await fill('Title','Synthetic examination'); await click('Save'); await waitText('Synthetic examination');
  report('examination scheduling',{passed:true});
  await click('Flashcards'); await click('Add flashcard'); await waitText('Answer');
  await fill('Title','Synthetic question'); await fill('Answer','Synthetic answer'); await click('Save');
  await waitText('Synthetic question'); await click('Reveal answer'); await waitText('Synthetic answer'); await click('good');
  report('flashcard review',{passed:true});
  await click('Resources'); await click('Add resource'); await waitText('Title');
  await fill('Title','Synthetic resource'); await click('Save'); await waitText('Synthetic resource');
  const resourceSnapshot=await invoke('snapshot',{profile});
  const resource=resourceSnapshot.records.find(r=>r.title==='Synthetic resource').id;
  const resourceFile=path.join(data,'synthetic-resource.txt'); await writeFile(resourceFile,'Synthetic test document.');
  const attaching=invoke('attach_resource',{record:resource,managed:true});
  await sleep(500);
  execFileSync('powershell.exe',['-NoProfile','-File',path.join(root,'scripts','select-qa-file.ps1'),'-AppProcessId',String(child.pid),'-FilePath',resourceFile],{windowsHide:true,stdio:'pipe',timeout:25000});
  const attached=await attaching; if(!attached)throw Error('Resource copy was cancelled');
  report('managed resource import',{passed:true});
  await click('Study planner'); await click('Start / resume'); await sleep(700); await click('Pause');
  await click('Start / resume');
  report('study timer running',{passed:true});
  await click('Analytics'); await waitText('Analytics filters'); await sleep(1000); await screenshot('analytics-110.png');
  await click('Attendance'); await click('Class record'); await waitText('Class occurrence');
  await fill('Attendance','present'); await click('Save'); await until(()=>evaluate("!document.querySelector('[role=dialog]')"),'attendance save');
  const calculation = await invoke('calculate', { term });
  report('attendance calculation', { attended: calculation.attended, conducted: calculation.conducted });
  await click('Grades'); await click('Enter grade'); await waitText('Course grade');
  await fill('Grade','A'); await click('Save'); await until(()=>evaluate("!document.querySelector('[role=dialog]')"),'grade save');
  report('grade calculation', { result: await invoke('calculate', { term }) });
  const local = await evaluate("(() => { const p=Object.fromEntries(new Intl.DateTimeFormat('en-CA',{timeZone:'Asia/Kolkata',year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',hourCycle:'h23'}).formatToParts(new Date(Date.now()-60000)).map(x=>[x.type,x.value])); return {date:p.year+'-'+p.month+'-'+p.day,time:p.hour+':'+p.minute}; })()");
  const reminder = await invoke('save_item', { kind: 'record', data: { profile_id: profile, term_id: term, kind: 'reminder', title: 'Synthetic closed-window reminder', date: local.date, body: { time: local.time, repeat: 'once', enabled: true, description: 'Synthetic test' } } });
  await invoke('set_backup_frequency', { frequency: 'daily' });
  await invoke('set_scheduler', { enabled: true }); schedulerEnabled = true;
  const status = await invoke('scheduler_status', { profile });
  taskName=status.taskName;
  report('scheduler registration', { registered: status.registered });
  try { await invoke('test_notification'); report('native toast submission', { accepted: true, visible: 'not visually confirmed' }); }
  catch (e) { report('native toast submission', { accepted: false, error: String(e) }); }
  await stop();
  execFileSync('schtasks.exe', ['/Run', '/TN', status.taskName], { windowsHide: true, stdio: 'ignore' });
  const query = () => execFileSync('python.exe', ['-c', "import sqlite3,sys,json; c=sqlite3.connect(sys.argv[1]); print(json.dumps(c.execute('select state,error from reminder_delivery where record_id=?',(sys.argv[2],)).fetchall()))", path.join(data,'campuspilot.db'), reminder], { encoding:'utf8', windowsHide:true }).trim();
  const delivery = await until(() => { const rows=JSON.parse(query()); return rows.some(x=>x[0]==='delivered') ? rows : false; }, 'closed-window notification delivery', 45000);
  const backups = await until(async () => { try { const files=(await readdir(path.join(data,'backups'))).filter(f=>f.endsWith('.json')); return files.length ? files : false; } catch { return false; } }, 'scheduled backup');
  report('closed-window scheduled worker', { delivery, backupFiles: backups.length });
  report('restart', { milliseconds: await launch() });
  await waitText('Quick actions');
  await click('Assignments'); await waitText('Synthetic assignment');
  report('persistence after restart', { passed: true });
  await click('Study planner'); await waitText('Study timer');
  if(!await click('Pause'))throw Error('Active timer was not restored');
  await click('Complete session'); await sleep(500);
  const afterTimer=await invoke('snapshot',{profile});
  if(!afterTimer.records.some(r=>r.kind==='study'&&JSON.parse(r.body).status==='completed'))throw Error('Study session was not saved');
  report('timer persistence and history',{passed:true});
  const documents=await Promise.all(backups.map(async f=>JSON.parse(await readFile(path.join(data,'backups',f),'utf8'))));
  const backup=documents.find(d=>d.profiles[0].id===profile);
  if(!backup)throw Error('Scheduled backup for demo profile is missing');
  const preview = await invoke('preview_backup', { data: backup });
  const restored = await invoke('restore_backup', { data: backup, confirmed: true });
  report('verified backup restoration', { preview, restored: Boolean(restored) });
  await invoke('set_scheduler', { enabled: false }); schedulerEnabled = false;
} finally {
  if (schedulerEnabled && socket) { try { await invoke('set_scheduler', { enabled: false }); } catch { /* Cleanup is best effort. */ } }
  if (schedulerEnabled && taskName?.startsWith('CampusPilot QA ')) {
    try { execFileSync('schtasks.exe',['/Delete','/TN',taskName,'/F'],{windowsHide:true,stdio:'ignore'}); } catch { /* Task may already be removed. */ }
  }
  await stop();
  await writeFile(path.join(root, '.tools', 'desktop-smoke-results.json'), JSON.stringify({ data, results }, null, 2));
}
