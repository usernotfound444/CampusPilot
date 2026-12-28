import {lazy,Suspense,useEffect,useState,type FormEvent,type ReactNode} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {Field} from './PolicyEditor';
import {today,type Snapshot,type RecordItem,type Occurrence} from './types';
import {Exchange} from './exchange';
const Analytics=lazy(()=>import('./Analytics').then(m=>({default:m.Analytics})));

type Obj=Record<string,unknown>;
const api=<T,>(name:string,args:Obj={})=>invoke<T>(name,args);
export const body=(r:RecordItem):Obj=>{try{return JSON.parse(r.body)||{}}catch{return {}}};
const str=(x:unknown)=>x==null?'':String(x);
export const shift=(d:string,n:number)=>{const x=new Date(d+'T12:00:00');x.setDate(x.getDate()+n);return [x.getFullYear(),String(x.getMonth()+1).padStart(2,'0'),String(x.getDate()).padStart(2,'0')].join('-')};
type Spec={key:string;label:string;type?:'number'|'date'|'time'|'check'|'text'|'area';options?:string[];required?:boolean};
const field=(key:string,label:string,type?:Spec['type'],options?:string[]):Spec=>({key,label,type,options});
const kinds:Record<string,string>={'Assignments':'assignment','Examinations':'exam','Study planner':'study','Calendar':'event','Reminders':'reminder','Syllabus':'topic','Resources':'resource','PYQs':'pyq','Flashcards':'flashcard','Laboratory records':'lab','Goals':'goal','Notes':'note','Assessments':'assessment','Official results':'result'};
const notify=[field('notify','Send native reminder','check'),field('time','Local time','time'),field('repeat','Repeat','text',['once','daily','weekly','fortnightly'])];
const specs:Record<string,Spec[]>={
 assignment:[field('status','Submission','text',['pending','in progress','completed']),field('priority','Priority','text',['low','medium','high']),field('minutes','Estimated minutes','number'),field('actual_minutes','Actual minutes','number'),field('subtasks','Subtasks','area'),field('repeat','Repeat','text',['once','daily','weekly']),...notify.slice(0,2)],
 exam:[field('time','Start time','time'),field('minutes','Duration (minutes)','number'),field('location','Venue'),field('exam_type','Exam type','text',['mid-semester','final','quiz','viva','practical','other']),field('maximum','Maximum marks','number'),field('coverage','Syllabus coverage','area'),field('checklist','Preparation checklist','area'),field('status','Preparation','text',['pending','in progress','completed']),...notify.slice(0,1)],
 study:[field('time','Start time','time'),field('minutes','Minutes','number'),field('status','Status','text',['planned','completed','missed']),...notify.slice(0,1)],
 event:[field('time','Start time','time'),field('minutes','Duration (minutes)','number'),field('category','Category','text',['personal','holiday','project','other']),field('status','Event status','text',['active','cancelled']),...notify],
 reminder:[field('description','Message','area'),...notify,field('enabled','Enabled','check')],
 topic:[field('unit','Unit'),field('chapter','Chapter'),field('parent','Subtopic of'),field('status','Learning state','text',['not started','in progress','studied','revised','practiced','confident']),field('importance','Importance (1–5)','number'),field('minutes','Estimated minutes','number'),field('url','Resource link')],
 resource:[field('category','Category','text',['lecture notes','textbook','reference','lab manual','question paper','presentation','personal notes','link','other']),field('tags','Tags'),field('url','Web link'),field('favorite','Favorite','check')],
 pyq:[field('year','Academic year'),field('exam_type','Exam type'),field('unit','Units and topics'),field('difficulty','Difficulty','text',['easy','medium','hard']),field('status','Practice status','text',['not started','in progress','completed']),...notify],
 flashcard:[field('answer','Answer','area'),field('topic','Topic'),field('next_review','Next review','date'),...notify.slice(0,1)],
 lab:[field('number','Experiment number'),field('objective','Objective','area'),field('apparatus','Apparatus','area'),field('procedure','Procedure','area'),field('observations','Observations','area'),field('result','Result','area'),field('viva','Viva preparation','area'),field('status','Submission','text',['pending','in progress','completed']),field('marks','Marks','number'),field('template','Reusable template','check'),...notify.slice(0,1)],
 goal:[field('goal_type','Goal type','text',['CGPA','SGPA','subject grade','attendance','study hours','exam preparation','syllabus completion']),field('target','Target','number'),field('unit','Unit'),field('status','Status','text',['active','completed'])],
 note:[field('description','Note','area')],
 assessment:[field('component','Component','text',['mid-semester','final','quiz','assignment','lab','viva','project','attendance','other']),field('maximum','Maximum marks','number'),field('obtained','Obtained marks','number'),field('weight','Weight (%)','number'),field('status','Status','text',['pending','completed'])],
 result:[field('sgpa','Official SGPA','number'),field('cgpa','Official CGPA','number')]
};
function Dialog({title,close,children}:{title:string;close:()=>void;children:ReactNode}){
 useEffect(()=>{const f=(e:KeyboardEvent)=>{if(e.key==='Escape')close()};window.addEventListener('keydown',f);return()=>window.removeEventListener('keydown',f)},[close]);
 return <div className="overlay"><section role="dialog" aria-modal="true" aria-label={title} className="modal"><header><h2>{title}</h2><button className="secondary" onClick={close}>×</button></header>{children}</section></div>
}
function InputField({spec,value,change}:{spec:Spec;value:unknown;change:(v:unknown)=>void}){
 return <Field label={spec.label}>{spec.options?<select required={spec.required} value={str(value)} onChange={e=>change(e.target.value)}><option value="">Select</option>{spec.options.map(x=><option key={x}>{x}</option>)}</select>:spec.type==='check'?<input type="checkbox" checked={!!value} onChange={e=>change(e.target.checked)}/>:spec.type==='area'?<textarea value={str(value)} onChange={e=>change(e.target.value)}/>:<input required={spec.required} type={spec.type||'text'} min={spec.type==='number'?0:undefined} step={spec.type==='number'?'any':undefined} value={str(value)} onChange={e=>change(spec.type==='number'?(e.target.value===''?null:Number(e.target.value)):e.target.value)}/>}</Field>
}
function RecordEditor({kind,record,override,snap,term,profile,close,refresh}:{kind:string;record?:RecordItem;override?:{record:RecordItem;date:string};snap:Snapshot;term:string;profile:string;close:()=>void;refresh:()=>Promise<void>}){
 const [d,setD]=useState<Obj>({title:record?.title||override?.record.title||'',date:record?.date||override?.date||today(),subject_id:record?.subject_id||override?.record.subject_id||'',...(override?{...body(override.record),repeat:'once',parent:override.record.id,original_date:override.date}:record?body(record):{status:kind==='topic'?'not started':kind==='event'?'active':'pending',enabled:true,repeat:'once',time:'09:00',...(kind==='assessment'?{maximum:100,weight:0}:{}),...(kind==='flashcard'?{next_review:today()}:{} )})});
 const [err,setErr]=useState(''),[busy,setBusy]=useState(false);
 async function submit(e:FormEvent){e.preventDefault();setBusy(true);try{
  const {title,date,subject_id,...b}=d;
  await api('save_item',{kind:'record',data:{id:record?.id,profile_id:profile,term_id:record?.term_id||term||null,subject_id:subject_id||null,kind,title,date,body:b}});
  await refresh();close();
 }catch(x){setErr(String(x))}finally{setBusy(false)}}
 return <Dialog title={(record?'Edit ':'Add ')+kind} close={close}><form onSubmit={submit}><div className="form-grid">
 <Field label="Title"><input required value={str(d.title)} onChange={e=>setD({...d,title:e.target.value})}/></Field>
 <Field label={kind==='assignment'?'Deadline':'Date'}><input required type="date" value={str(d.date)} onChange={e=>setD({...d,date:e.target.value})}/></Field>
 <Field label="Subject"><select required={kind==='assessment'} value={str(d.subject_id)} onChange={e=>setD({...d,subject_id:e.target.value})}><option value="">None</option>{snap.subjects.filter(s=>s.term_id===term).map(s=><option key={s.id} value={s.id}>{s.name}</option>)}</select></Field>
 {(specs[kind]||[]).map(f=><InputField key={f.key} spec={f} value={d[f.key]} change={v=>setD({...d,[f.key]:v})}/>)}
 </div>{err&&<p className="error">{err}</p>}<footer><button type="button" className="secondary" onClick={close}>Cancel</button><button className="primary" disabled={busy}>Save</button></footer></form></Dialog>
}
type Rule={id?:string;termId:string;subjectId:string;start:string;end:string;weekday:number;interval:number;time:string;duration:number;room:string;kind:string;holidays:string[]};
function RuleEditor({initial,snap,term,close,refresh}:{initial?:Rule;snap:Snapshot;term:string;close:()=>void;refresh:()=>Promise<void>}){
 const t=snap.terms.find(x=>x.id===term);
 const [r,setR]=useState<Rule>(initial||{termId:term,subjectId:snap.subjects.find(s=>s.term_id===term)?.id||'',start:t?.start_date||today(),end:t?.end_date||today(),weekday:0,interval:1,time:'09:00',duration:60,room:'',kind:'lecture',holidays:[]});
 const [hol,setHol]=useState(r.holidays.join(', ')),[preview,setPreview]=useState<{dates:string[];conflicts:Obj[]}|null>(null),[err,setErr]=useState('');
 const rule=()=>({...r,holidays:hol.split(',').map(x=>x.trim()).filter(Boolean)});
 async function check(){try{setPreview(await api('preview_rule',{rule:rule()}));setErr('')}catch(e){setErr(String(e))}}
 async function save(){try{const conflict=!!preview?.conflicts.length;if(conflict&&!window.confirm('Save classes despite the listed conflicts?'))return;
 await api('save_rule',{rule:rule(),allowConflicts:conflict});await refresh();close()}catch(e){setErr(String(e))}}
 return <Dialog title="Recurring class" close={close}><div className="form-grid">
 <Field label="Subject"><select value={r.subjectId} onChange={e=>{setR({...r,subjectId:e.target.value});setPreview(null)}}>{snap.subjects.filter(s=>s.term_id===term).map(s=><option key={s.id} value={s.id}>{s.name}</option>)}</select></Field>
 {(['start','end','time','duration','room'] as const).map(k=><Field key={k} label={{start:'Start date',end:'End date',time:'Start time',duration:'Duration (minutes)',room:'Room'}[k]}><input type={k==='start'||k==='end'?'date':k==='time'?'time':k==='duration'?'number':'text'} value={r[k]} onChange={e=>{setR({...r,[k]:k==='duration'?Number(e.target.value):e.target.value});setPreview(null)}}/></Field>)}
 <Field label="Weekday"><select value={r.weekday} onChange={e=>{setR({...r,weekday:Number(e.target.value)});setPreview(null)}}>{['Monday','Tuesday','Wednesday','Thursday','Friday','Saturday','Sunday'].map((x,i)=><option value={i} key={x}>{x}</option>)}</select></Field>
 <Field label="Repeat"><select value={r.interval} onChange={e=>{setR({...r,interval:Number(e.target.value)});setPreview(null)}}><option value={1}>Weekly</option><option value={2}>Alternate weeks</option></select></Field>
 <Field label="Session type"><select value={r.kind} onChange={e=>{setR({...r,kind:e.target.value});setPreview(null)}}>{['lecture','lab','tutorial','other'].map(x=><option key={x}>{x}</option>)}</select></Field>
 <Field label="Holiday dates (YYYY-MM-DD, comma separated)"><input value={hol} onChange={e=>{setHol(e.target.value);setPreview(null)}}/></Field></div>
 {preview&&<div className="result"><b>{preview.dates.length} occurrences</b><p>{preview.dates.join(', ')}</p>{preview.conflicts.map((x,i)=><p className="error" key={i}>Conflict · {str(x.date)} {str(x.time)} {str(x.subject)}</p>)}</div>}
 {err&&<p className="error">{err}</p>}<footer><button className="secondary" onClick={()=>void check()}>Preview</button><button className="primary" disabled={!preview} onClick={()=>void save()}>Save schedule</button></footer></Dialog>
}
type TimerState={mode:'stopwatch'|'countdown'|'pomodoro';subject:string;minutes:number;short:number;long:number;phase:'work'|'break';cycles:number;elapsed:number;started:number|null};
const timerDefault:TimerState={mode:'stopwatch',subject:'',minutes:25,short:5,long:15,phase:'work',cycles:0,elapsed:0,started:null};
function StudyTimer({snap,term,profile,refresh}:{snap:Snapshot;term:string;profile:string;refresh:()=>Promise<void>}){
 const [t,setT]=useState<TimerState>(()=>{try{return JSON.parse(localStorage.getItem('campuspilot-timer:'+profile)||'null')||timerDefault}catch{return timerDefault}});
 const [now,setNow]=useState(Date.now()),[err,setErr]=useState('');
 useEffect(()=>{localStorage.setItem('campuspilot-timer:'+profile,JSON.stringify(t))},[t,profile]);
 useEffect(()=>{const i=setInterval(()=>setNow(Date.now()),500);return()=>clearInterval(i)},[]);
 const ms=t.elapsed+(t.started?Math.max(0,now-t.started):0);
 const limit=(t.phase==='break'?(t.cycles%4===0?t.long:t.short):t.minutes)*60000;
 const shown=t.mode==='stopwatch'?ms:Math.max(0,limit-ms);
 const seconds=Math.floor(shown/1000);
 function pause(){setT({...t,elapsed:ms,started:null})}
 async function finish(){
  try{
   const elapsed=Math.min(ms,t.mode==='stopwatch'?Infinity:limit);
   if(t.phase==='work'&&elapsed>0)await api('save_item',{kind:'record',data:{profile_id:profile,term_id:term,subject_id:t.subject||null,kind:'study',title:'Study session',date:today(),body:{minutes:elapsed/60000,status:'completed',time:new Date().toTimeString().slice(0,5)}}});
   setT(t.mode==='pomodoro'?{...t,phase:t.phase==='work'?'break':'work',cycles:t.cycles+(t.phase==='work'?1:0),elapsed:0,started:null}:{...t,elapsed:0,started:null});await refresh();setErr('');
  }catch(e){setErr(String(e))}
 }
 return <section className="card"><h3>Study timer</h3><div className="form-grid">
 <Field label="Mode"><select value={t.mode} disabled={!!t.started} onChange={e=>setT({...timerDefault,...t,mode:e.target.value as TimerState['mode'],elapsed:0,started:null,phase:'work'})}>{['stopwatch','countdown','pomodoro'].map(x=><option key={x}>{x}</option>)}</select></Field>
 <Field label="Subject"><select value={t.subject} onChange={e=>setT({...t,subject:e.target.value})}><option value="">General study</option>{snap.subjects.filter(s=>s.term_id===term).map(s=><option value={s.id} key={s.id}>{s.name}</option>)}</select></Field>
 {t.mode!=='stopwatch'&&(['minutes',...(t.mode==='pomodoro'?['short','long']:[])] as ('minutes'|'short'|'long')[]).map(k=><Field key={k} label={k+' minutes'}><input type="number" min="1" value={t[k]} disabled={!!t.started} onChange={e=>setT({...t,[k]:Math.max(1,Number(e.target.value))})}/></Field>)}
 </div><div className="stat">{String(Math.floor(seconds/60)).padStart(2,'0')}:{String(seconds%60).padStart(2,'0')} <small>{t.mode==='pomodoro'?t.phase:''}</small></div>
 <div className="actions"><button className="primary" onClick={()=>t.started?pause():setT({...t,started:Date.now()})}>{t.started?'Pause':'Start / resume'}</button><button className="secondary" onClick={()=>void finish()}>Complete session</button><button className="secondary" onClick={()=>{if(window.confirm('Discard the active timer?'))setT({...timerDefault})}}>Reset</button></div>
 {t.mode!=='stopwatch'&&ms>=limit&&<p className="muted">Time is up. Complete the session to save it.</p>}{err&&<p className="error">{err}</p>}</section>
}
function BackupPanel({profile,choose}:{profile:string;refresh:()=>Promise<void>;choose:(id:string)=>Promise<void>}){
 const [data,setData]=useState<unknown>(null),[preview,setPreview]=useState<Obj|null>(null),[err,setErr]=useState(''),[message,setMessage]=useState('');
 const [schedule,setSchedule]=useState<Obj|null>(null);
 useEffect(()=>{api<Obj>('backup_status').then(setSchedule).catch(e=>setErr(String(e)))},[]);
 async function load(file?:File){setPreview(null);setData(null);setErr('');if(!file)return;
  try{if(file.size>30_000_000)throw Error('Backup exceeds 30 MB.');const v=JSON.parse(await file.text());const p=await api<Obj>('preview_backup',{data:v});setData(v);setPreview(p)}catch(e){setErr(String(e))}
 }
 return <section className="card"><h3>Backup and recovery</h3><p>Restore creates a separate profile. Managed files are included within the 30 MB backup limit. Linked files stay at their original locations. Backups are unencrypted.</p>
 <div className="actions"><button className="primary" onClick={()=>api<boolean>('export_backup',{profile}).then(ok=>setMessage(ok?'Backup saved.':'Save cancelled.')).catch(e=>setErr(String(e)))}>Export backup</button>
 <label className="file">Select backup<input type="file" accept=".json,application/json" onChange={e=>void load(e.target.files?.[0])}/></label></div>
 {preview&&<div className="result"><b>{str(preview.name)}</b><p>{str(preview.terms)} semesters · {str(preview.records)} records</p><button className="primary" onClick={()=>{if(window.confirm('Restore this backup as a new profile?'))api<string>('restore_backup',{data,confirmed:true}).then(async id=>{await choose(id);setPreview(null)}).catch(e=>setErr(String(e)))}}>Confirm restore</button></div>}
 <h4>Scheduled local backups</h4><p className="muted">Requires the Windows reminder scheduler. Files are saved in the CampusPilot data folder.</p>
 <Field label="Frequency"><select value={str(schedule?.frequency)||'off'} onChange={e=>api('set_backup_frequency',{frequency:e.target.value}).then(()=>api<Obj>('backup_status')).then(setSchedule).catch(x=>setErr(String(x)))}>{['off','daily','weekly'].map(x=><option key={x}>{x}</option>)}</select></Field>
 <small>Last backup {str(schedule?.last)||'never'} {str(schedule?.error)}</small>
 {message&&<p>{message}</p>}{err&&<p className="error">{err}</p>}</section>
}
function Planner({term,refresh}:{term:string;refresh:()=>Promise<void>}){
 const [r,setR]=useState({term,start:today(),days:7,from:'16:00',until:'20:00',block:25,rest:5}),[blocks,setBlocks]=useState<Obj[]|null>(null),[err,setErr]=useState('');
 const request={...r,term};
 return <section className="card"><h3>Generate a study plan</h3><p className="muted">Uses unfinished topics, upcoming deadlines, classes and existing sessions. Review before saving.</p><div className="form-grid">
 {(['start','days','from','until','block','rest'] as const).map(k=><Field key={k} label={{start:'Start date',days:'Days (1–14)',from:'Available from',until:'Available until',block:'Block minutes',rest:'Break minutes'}[k]}><input type={k==='start'?'date':k==='from'||k==='until'?'time':'number'} min={k==='rest'?0:1} value={r[k]} onChange={e=>{setR({...r,[k]:['days','block','rest'].includes(k)?Number(e.target.value):e.target.value});setBlocks(null)}}/></Field>)}</div>
 <button className="secondary" onClick={()=>api<Obj[]>('plan_preview',{request}).then(x=>{setBlocks(x);setErr('')}).catch(e=>setErr(String(e)))}>Preview plan</button>
 {blocks&&<><div className="result">{blocks.length?blocks.map((b,i)=><p key={i}>{str(b.date)} {str(b.time)} · {str(b.title)} · {str(b.minutes)} min</p>):<p>No available blocks or unfinished topics.</p>}</div>
 <button className="primary" disabled={!blocks.length} onClick={()=>api('plan_commit',{request,confirmed:true}).then(async()=>{setBlocks(null);await refresh()}).catch(e=>setErr(String(e)))}>Save generated plan</button></>}
 {err&&<p className="error">{err}</p>}</section>
}
function CalendarView({snap,term,edit,override,occurrence}:{snap:Snapshot;term:string;edit:(r:RecordItem)=>void;override:(r:RecordItem,date:string)=>void;occurrence:(o:Occurrence)=>void}){
 const [anchor,setAnchor]=useState(today()),[view,setView]=useState<'month'|'week'|'day'|'list'>('month');
 const date=new Date(anchor+'T12:00:00');const first=anchor.slice(0,7)+'-01';
 const monthStart=shift(first,-((new Date(first+'T12:00:00').getDay()+6)%7));
 const weekStart=shift(anchor,-((date.getDay()+6)%7));
 const days=Array.from({length:view==='month'?42:view==='week'?7:1},(_,i)=>shift(view==='month'?monthStart:view==='week'?weekStart:anchor,i));
 const subjects=snap.subjects.filter(s=>s.term_id===term);
 const classes=snap.occurrences.filter(o=>subjects.some(s=>s.id===o.subject_id)&&o.status!=='cancelled');
 const records=snap.records.filter(r=>!r.term_id||r.term_id===term);
 function events(d:string){
  const a:{id:string;label:string;time:string;action:()=>void;kind:string}[]=[];
  classes.filter(o=>o.date===d).forEach(o=>a.push({id:o.id,label:subjects.find(s=>s.id===o.subject_id)?.name||'Class',time:o.time,action:()=>occurrence(o),kind:o.kind}));
  records.filter(r=>['assignment','exam','lab','study','event','reminder','flashcard'].includes(r.kind)).forEach(r=>{
   const b=body(r);const date=r.kind==='flashcard'?str(b.next_review)||r.date:r.date;
   const diff=Math.round((new Date(d+'T12:00:00').getTime()-new Date(date+'T12:00:00').getTime())/86400000);
   const step=b.repeat==='daily'?1:b.repeat==='weekly'?7:b.repeat==='fortnightly'?14:0;
   const replaced=records.some(x=>x.kind==='event'&&body(x).parent===r.id&&body(x).original_date===d);
   if(b.status==='cancelled'||replaced)return;
   if(diff===0||r.kind==='event'&&step>0&&diff>0&&diff%step===0)a.push({id:r.id,label:r.title,time:str(b.time),action:()=>r.kind==='event'&&step>0?override(r,d):edit(r),kind:r.kind});
  });return a.sort((a,b)=>a.time.localeCompare(b.time))
 }
 function move(n:number){if(view==='month'){const x=new Date(anchor+'T12:00:00');x.setDate(1);x.setMonth(x.getMonth()+n);setAnchor([x.getFullYear(),String(x.getMonth()+1).padStart(2,'0'),'01'].join('-'))}else setAnchor(shift(anchor,n*(view==='week'?7:1)))}
 return <section className="card"><h3>Academic calendar</h3><div className="actions"><button className="secondary" onClick={()=>move(-1)}>‹</button><input style={{width:'auto'}} type="date" value={anchor} onChange={e=>setAnchor(e.target.value||today())}/><button className="secondary" onClick={()=>move(1)}>›</button>
 {(['month','week','day','list'] as const).map(v=><button key={v} className={view===v?'primary':'secondary'} onClick={()=>setView(v)}>{v}</button>)}</div>
 {view==='list'?<div>{[...new Set([...classes.map(o=>o.date),...records.map(r=>r.date)])].sort().map(d=><div className="result" key={d}><b>{d}</b>{events(d).map(e=><p key={e.id}><button className="secondary" onClick={e.action}>{e.time} {e.label}</button></p>)}</div>)}</div>:<div className={'calendar-grid '+(view==='day'?'single':view==='week'?'week':'')}>{days.map(d=><div className="calendar-cell" key={d}><b>{d}</b>{events(d).map(e=><button className="calendar-event" key={e.id} onClick={e.action}>{e.time} {e.label}<small>{e.kind}</small></button>)}</div>)}</div>}
 </section>
}
export function SearchPanel({profile,select}:{profile:string;select:(r:{id:string;term_id:string;kind:string;title:string})=>void}){
 const [q,setQ]=useState(''),[results,setResults]=useState<{id:string;term_id:string;kind:string;title:string}[]>([]),[err,setErr]=useState('');
 useEffect(()=>{let active=true;const t=setTimeout(()=>{api<typeof results>('search_index',{profile,query:q}).then(x=>{if(active){setResults(x);setErr('')}}).catch(e=>{if(active)setErr(String(e))})},150);return()=>{active=false;clearTimeout(t)}},[q,profile]);
 return <><input autoFocus placeholder="Search titles across all semesters" value={q} onChange={e=>setQ(e.target.value)}/>{results.map(r=><div className="row" key={r.id}><span>{r.title}<small>{r.kind}</small></span><button className="secondary" onClick={()=>select(r)}>Open</button></div>)}{err&&<p className="error">{err}</p>}</>
}
export function Workspace({page,snap,term,profile,refresh,choose,occurrence,initialKind,clearQuick}:{page:string;snap:Snapshot;term:string;profile:string;refresh:()=>Promise<void>;choose:(id:string)=>Promise<void>;occurrence:(o:Occurrence)=>void;initialKind:string;clearQuick:()=>void}){
 const [editor,setEditor]=useState<{kind:string;record?:RecordItem;override?:{record:RecordItem;date:string}}|null>(()=>initialKind?{kind:initialKind}:null),[rule,setRule]=useState<Rule|null|undefined>(undefined),[err,setErr]=useState(''),[filter,setFilter]=useState(''),[reveal,setReveal]=useState(''),[status,setStatus]=useState<Obj|null>(null);
 const kind=kinds[page];const rows=snap.records.filter(r=>(!r.term_id||r.term_id===term)&&r.kind===kind&&r.title.toLowerCase().includes(filter.toLowerCase())).sort((a,b)=>a.date.localeCompare(b.date));
 const subject=(id:string|null)=>snap.subjects.find(s=>s.id===id)?.name||'General';
 async function action(cmd:string,args:Obj={}){try{await api(cmd,args);await refresh();setErr('')}catch(e){setErr(String(e))}}
 useEffect(()=>{if(page==='Reminders')api<Obj>('scheduler_status',{profile}).then(setStatus).catch(e=>setErr(String(e)))},[page,snap,profile]);
 async function scheduler(enabled:boolean){try{if(enabled&&!window.confirm('Enable per-user Windows reminders while signed in?'))return;await api('set_scheduler',{enabled});setStatus(await api('scheduler_status',{profile}));setErr('')}catch(e){setErr(String(e))}}
 async function automatic(changes:Obj){const a=(status?.automatic||{}) as Obj;try{await api('set_automatic',{profile,classes:!!a.classes,attendance:!!a.attendance,lead:Number(a.lead??15),...changes});setStatus(await api('scheduler_status',{profile}))}catch(e){setErr(String(e))}}
 function edit(r:RecordItem){setEditor({kind:r.kind,record:r})}
 function override(r:RecordItem,date:string){setEditor({kind:'event',override:{record:r,date}})}
 async function review(r:RecordItem,rating:string){await action('review_card',{card:r.id,rating});setReveal('')}
 if(page==='Backup')return <BackupPanel profile={profile} refresh={refresh} choose={choose}/>;
 if(page==='Analytics')return <Suspense fallback={<p className="empty">Loading analytics…</p>}><Analytics snap={snap} term={term}/></Suspense>;
 return <>
 {page==='Timetable'&&<><section className="card"><h3>Recurring classes</h3><div className="actions"><button className="primary" onClick={()=>setRule(null)}>Add recurring class</button><Exchange snap={snap} term={term} profile={profile} refresh={refresh}/></div>
 {snap.rules?.filter(r=>r.term_id===term).map(r=>{let b:Rule;try{b=JSON.parse(r.body)}catch{return null}return <div className="row" key={r.id}><span>{subject(r.subject_id||null)} · {b.time}<small>{b.start} – {b.end} · {b.interval===2?'alternate weeks':'weekly'}</small></span><div className="actions"><button className="secondary" onClick={()=>setRule({...b,id:r.id})}>Edit</button><button className="secondary" onClick={()=>{if(window.confirm('Remove future unrecorded occurrences from this rule?'))void action('delete_rule',{id:r.id,confirmed:true})}}>Remove</button></div></div>})}</section>
 <CalendarView snap={snap} term={term} edit={edit} override={override} occurrence={occurrence}/></>}
 {page==='Calendar'&&<CalendarView snap={snap} term={term} edit={edit} override={override} occurrence={occurrence}/>}
 {page==='Study planner'&&<><StudyTimer snap={snap} term={term} profile={profile} refresh={refresh}/><Planner term={term} refresh={refresh}/></>}
 {page==='Reminders'&&<section className="card"><h3>Windows notification service</h3><p>Runs every minute while you are signed in. Delivery can be affected by Windows notification settings, sleep and power state.</p><p>Task {status?.registered?'registered':'not registered'} · Last run {str(status?.lastRun)||'never'}</p>{!!status?.warning&&<p className="error">{str(status.warning)}</p>}{!!status?.error&&<p className="error">{str(status.error)}</p>}
 <div className="actions"><button className="primary" onClick={()=>void scheduler(!status?.registered)}>{status?.registered?'Disable scheduler':'Enable scheduler'}</button><button className="secondary" onClick={()=>api('test_notification').then(()=>setErr('')).catch(e=>setErr(String(e)))}>Send test notification</button><button className="secondary" onClick={()=>api<Obj>('scheduler_status',{profile}).then(setStatus).catch(e=>setErr(String(e)))}>Refresh health</button></div>
 <h4>Automatic reminders for this profile</h4>
 {(['classes','attendance'] as const).map(k=><label className="check" key={k}><input type="checkbox" checked={!!((status?.automatic||{}) as Obj)[k]} onChange={e=>void automatic({[k]:e.target.checked})}/>{k==='classes'?'Upcoming classes':'Low attendance under stored policy'}</label>)}
 <Field label="Class reminder lead (minutes)"><input type="number" min="0" max="1440" defaultValue={Number(((status?.automatic||{}) as Obj).lead??15)} onBlur={e=>void automatic({lead:Number(e.target.value)})}/></Field>
 <h4>Delivery history</h4>{snap.deliveries?.map(d=><div className="row" key={d.id}><span>{snap.records.find(r=>r.id===d.record_id)?.title} · {d.state}<small>{d.due} {d.error}</small></span><div className="actions"><button className="secondary" onClick={()=>void action('delivery_action',{id:d.id,action:'snooze'})}>Snooze 10 min</button><button className="secondary" onClick={()=>void action('delivery_action',{id:d.id,action:'dismiss'})}>Dismiss</button></div></div>)}</section>}
 {page==='Syllabus'&&<Exchange snap={snap} term={term} profile={profile} refresh={refresh} syllabus/>}
 {page==='Flashcards'&&<Exchange snap={snap} term={term} profile={profile} refresh={refresh} initial="flashcard" only="flashcard"/>}
 {page==='Timetable'?<section className="card"><h3>Class occurrences</h3>{snap.occurrences.filter(o=>snap.subjects.some(s=>s.id===o.subject_id&&s.term_id===term)).sort((a,b)=>(a.date+a.time).localeCompare(b.date+b.time)).map(o=><div className="row" key={o.id}><span>{o.date} {o.time} · {subject(o.subject_id)}<small>{o.kind} · {o.status}</small></span><button className="secondary" onClick={()=>occurrence(o)}>Edit occurrence</button></div>)}</section>:kind&&<section className="card"><div className="actions"><button className="primary" onClick={()=>setEditor({kind})}>Add {kind}</button>
 {page==='Calendar'&&<Exchange snap={snap} term={term} profile={profile} refresh={refresh}/>}</div>
 <input placeholder="Filter this list" value={filter} onChange={e=>setFilter(e.target.value)} style={{margin:'12px 0'}}/>
 {rows.map(r=>{const b=body(r);return <div className="result" key={r.id}><div className="row"><span><b>{r.title}</b><small>{r.date} · {subject(r.subject_id)} · {str(b.status)||kind}</small></span><div className="actions">
 <button className="secondary" onClick={()=>edit(r)}>Edit</button><button className="secondary" onClick={()=>{if(window.confirm('Remove this record? Original linked files will be kept.'))void action('delete_record',{id:r.id,confirmed:true})}}>Remove</button></div></div>
 {kind==='assignment'&&b.status!=='completed'&&<button className="secondary" onClick={()=>void action('complete_assignment',{id:r.id})}>Mark submitted</button>}
 {['resource','pyq','lab','assignment','topic','exam','assessment','note'].includes(kind)&&<><div className="actions"><button className="secondary" onClick={()=>api('attach_resource',{record:r.id,managed:true}).then(refresh).catch(e=>setErr(String(e)))}>Copy file</button><button className="secondary" onClick={()=>api('attach_resource',{record:r.id,managed:false}).then(refresh).catch(e=>setErr(String(e)))}>Link file</button>
 {!!b.url&&<button className="secondary" onClick={()=>void action('open_resource',{record:r.id,folder:false})}>Open web link</button>}</div>
 {snap.attachments?.filter(a=>a.record_id===r.id).map(a=><div className="row" key={a.id}><span>{a.filename}<small>{a.storage}</small></span><div className="actions">
 <button className="secondary" onClick={()=>void action('open_resource',{record:r.id,attachmentId:a.id,folder:false})}>Open</button><button className="secondary" onClick={()=>void action('open_resource',{record:r.id,attachmentId:a.id,folder:true})}>Folder</button>
 <button className="secondary" onClick={()=>{if(window.confirm('Remove this attachment?'))void action('remove_attachment',{id:a.id,confirmed:true})}}>Remove</button></div></div>)}</>}
 {kind==='flashcard'&&<><button className="secondary" onClick={()=>setReveal(reveal===r.id?'':r.id)}>Reveal answer</button>{reveal===r.id&&<><p>{str(b.answer)}</p><div className="actions">{['again','hard','good','easy'].map(x=><button className="secondary" key={x} onClick={()=>void review(r,x)}>{x}</button>)}</div></>}</>}
 {kind==='assessment'&&<small>{str(b.obtained)||'Pending'} / {str(b.maximum)} · Weight {str(b.weight)}%</small>}
 {kind==='topic'&&<small>{str(b.unit)} / {str(b.chapter)} · {str(b.importance)}</small>}
 {kind==='goal'&&<small>{str(b.goal_type)} · Target {str(b.target)} {str(b.unit)}</small>}
 {kind==='result'&&<small>Official SGPA {str(b.sgpa)||'—'} · Official CGPA {str(b.cgpa)||'—'}</small>}
 </div>})}{!rows.length&&<p className="empty">No {kind} records in this semester.</p>}</section>}
 {page==='Assessments'&&snap.subjects.filter(s=>s.term_id===term).map(s=><AssessmentTotal key={s.id} id={s.id} name={s.name} term={term} revision={snap.records}/>)}
 {page==='Examinations'&&<ExamSchedule snap={snap} term={term}/>}
 {page==='Goals'&&<GoalProgress snap={snap} term={term}/>}
 {page==='Syllabus'&&<section className="card"><h3>Completion</h3>{snap.subjects.filter(s=>s.term_id===term).map(s=>{const topics=rows.filter(r=>r.subject_id===s.id);const done=topics.filter(r=>['studied','revised','practiced','confident'].includes(str(body(r).status))).length;return <p key={s.id}>{s.name} · {done}/{topics.length} topics</p>})}</section>}
 {editor&&<RecordEditor kind={editor.kind} record={editor.record} override={editor.override} snap={snap} term={term} profile={profile} close={()=>{setEditor(null);clearQuick()}} refresh={refresh}/>}
 {rule!==undefined&&<RuleEditor initial={rule||undefined} snap={snap} term={term} close={()=>setRule(undefined)} refresh={refresh}/>}
 {err&&<p className="error">{err}</p>}
 </>
}
function ExamSchedule({snap,term}:{snap:Snapshot;term:string}){
 const exams=snap.records.filter(r=>r.kind==='exam'&&r.term_id===term).sort((a,b)=>a.date.localeCompare(b.date));
 const stamp=(date:string,time:string)=>new Date(date+'T'+(time||'09:00')+':00').getTime();
 const spans=exams.map(r=>{const b=body(r),start=stamp(r.date,str(b.time));return {r,start,end:start+Number(b.minutes||60)*60000}});
 const classes=snap.occurrences.filter(o=>o.status!=='cancelled'&&snap.subjects.some(s=>s.id===o.subject_id&&s.term_id===term)).map(o=>{
  const start=stamp(o.date,o.time),duration=snap.classDetails?.find(x=>x.occurrence_id===o.id)?.duration||60;
  return {start,end:start+duration*60000,name:snap.subjects.find(s=>s.id===o.subject_id)?.name||'Class'};
 });
 return <section className="card"><h3>Examination timetable</h3>{spans.length?spans.map(x=>{
  const conflicts=[...classes,...spans.filter(y=>y.r.id!==x.r.id).map(y=>({...y,name:y.r.title}))].filter(y=>x.start<y.end&&y.start<x.end);
  const days=Math.round((new Date(x.r.date+'T12:00:00').getTime()-new Date(today()+'T12:00:00').getTime())/86400000);
  return <div className="result" key={x.r.id}><b>{x.r.title}</b><p>{x.r.date} · {str(body(x.r).time)} · {days<0?'Past':days===0?'Today':days+' days remaining'}</p>
   {conflicts.map((c,i)=><small className="error" key={i}>Schedule conflict with {c.name}</small>)}</div>
 }):<p className="empty">No examinations scheduled.</p>}</section>
}
function AssessmentTotal({id,name,term,revision}:{id:string;name:string;term:string;revision:RecordItem[]}){
 const [v,setV]=useState<Obj|null>(null),[err,setErr]=useState('');
 const [grade,setGrade]=useState('');
 useEffect(()=>{api<Obj>('assessment_totals',{subject:id}).then(setV).catch(e=>setErr(String(e)))},[id,revision]);
 return <section className="card"><h3>{name}</h3>{v&&<p>Completed weight {str(v.completedWeight)}% · Earned {Number(v.earned).toFixed(2)} / {str(v.completedWeight)} · Pending {str(v.pendingWeight)}%</p>}
 {v&&Number(v.completedWeight)>=99.999&&<button className="secondary" onClick={()=>api<string>('grade_from_marks',{term,marks:Number(v.earned)}).then(setGrade).catch(e=>setErr(String(e)))}>Estimate absolute grade</button>}
 {grade&&<p>Predicted grade · {grade}</p>}{err&&<p className="error">{err}</p>}</section>
}
function GoalProgress({snap,term}:{snap:Snapshot;term:string}){
 const [calc,setCalc]=useState<import('./types').Calculation|null>(null),[err,setErr]=useState('');
 useEffect(()=>{api<import('./types').Calculation>('calculate',{term}).then(setCalc).catch(e=>setErr(String(e)))},[term,snap]);
 const records=snap.records.filter(r=>r.term_id===term);
 return <section className="card"><h3>Goal progress</h3>{records.filter(r=>r.kind==='goal').map(r=>{
  const g=body(r),target=Number(g.target);let current:number|null=null;
  if(g.goal_type==='CGPA')current=calc?.cgpa??null;
  if(g.goal_type==='SGPA')current=calc?.sgpa??null;
  if(g.goal_type==='attendance')current=calc&&calc.conducted?100*calc.attended/calc.conducted:null;
  if(g.goal_type==='subject grade'&&r.subject_id){const grade=snap.grades.find(x=>x.subject_id===r.subject_id&&x.source==='official');current=calc?.policy.grading.bands.find(b=>b.label===grade?.grade)?.points??null}
  if(g.goal_type==='study hours')current=records.filter(x=>x.kind==='study'&&body(x).status==='completed').reduce((n,x)=>n+Number(body(x).minutes||0)/60,0);
  if(g.goal_type==='syllabus completion'){const ts=records.filter(x=>x.kind==='topic');current=ts.length?100*ts.filter(x=>['studied','revised','practiced','confident'].includes(str(body(x).status))).length/ts.length:null}
  if(g.goal_type==='exam preparation'){const es=records.filter(x=>x.kind==='exam');current=es.length?100*es.filter(x=>body(x).status==='completed').length/es.length:null}
  return <div className="result" key={r.id}><b>{r.title}</b><p>{str(g.goal_type)} · {current===null?'No recorded progress':current.toFixed(2)} / {target}</p>
   {current!==null&&target>0&&<><div className="bar"><i style={{width:Math.min(100,100*current/target)+'%'}}/></div><small>{current>=target?'Target reached':'Remaining: '+(target-current).toFixed(2)+' '+str(g.unit)}</small></>}</div>
 })}{err&&<p className="error">{err}</p>}</section>
}
