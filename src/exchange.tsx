import {useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {Field} from './PolicyEditor';
import {today,type Snapshot,type Calculation} from './types';

type Obj=Record<string,unknown>;
export function parseCsv(input:string):string[][]{
 const s=input.replace(/^\uFEFF/,'');const rows:string[][]=[];let row:string[]=[],cell='',quoted=false;
 for(let i=0;i<s.length;i++){
  const c=s[i];
  if(quoted){if(c==='"'&&s[i+1]==='"'){cell+='"';i++}else if(c==='"')quoted=false;else cell+=c}
  else if(c==='"'&&cell==='')quoted=true;
  else if(c===','){row.push(cell);cell=''}
  else if(c==='\n'||c==='\r'){if(c==='\r'&&s[i+1]==='\n')i++;row.push(cell);if(row.some(Boolean))rows.push(row);row=[];cell=''}
  else cell+=c;
 }
 if(quoted)throw Error('Unclosed CSV quotation.');
 row.push(cell);if(row.some(Boolean))rows.push(row);return rows;
}
export function csvCell(v:unknown):string{
 let s=String(v??'');
 if(/^[\s]*[=+@-]/.test(s)||/^[\t\r\n]/.test(s))s="'"+s;
 return /[",\r\n]/.test(s)?'"'+s.replace(/"/g,'""')+'"':s;
}
export const csv=(rows:unknown[][])=>rows.map(r=>r.map(csvCell).join(',')).join('\r\n');
export const htmlText=(v:unknown)=>String(v??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]||c));
export function printableSummary(snap:Snapshot,term:string,calc:Calculation):string{
 const t=snap.terms.find(x=>x.id===term),p=snap.policies.find(x=>x.id===t?.policy_id);
 const rows=snap.subjects.filter(s=>s.term_id===term).map(s=>{
  const a=calc.subjects.find(x=>x.id===s.id),g=snap.grades.find(x=>x.subject_id===s.id&&x.source==='official');
  const pct=a?.conducted?(100*a.attended/a.conducted).toFixed(2)+'%':'—';
  return '<tr>'+[s.code,s.name,s.credits,pct,g?.grade||'—'].map(x=>'<td>'+htmlText(x)+'</td>').join('')+'</tr>';
 }).join('');
 return '<!doctype html><html lang="en"><meta charset="utf-8"><title>Academic summary</title><style>body{font:14px system-ui;margin:2cm;color:#172333}table{border-collapse:collapse;width:100%}td,th{border:1px solid #bbb;padding:8px;text-align:left}@media print{body{margin:1cm}}</style><h1>Academic summary</h1><p>'+htmlText(snap.profiles[0]?.name)+' · '+htmlText(t?.name)+'</p><p>Policy '+htmlText(p?.name)+' v'+htmlText(p?.version)+'</p><table><thead><tr><th>Code</th><th>Subject</th><th>Credits</th><th>Attendance</th><th>Entered grade</th></tr></thead><tbody>'+rows+'</tbody></table><p>Calculated SGPA: '+htmlText(calc.sgpa??'—')+' · Calculated CGPA: '+htmlText(calc.cgpa??'—')+'</p><p>Attendance and calculated GPA use the selected policy. Official results remain as entered.</p></html>';
}
function SummaryExport({snap,term}:{snap:Snapshot;term:string}){
 const [error,setError]=useState('');
 async function save(){try{const calc=await invoke<Calculation>('calculate',{term});await invoke('save_text',{name:'campuspilot-summary.html',format:'html',content:printableSummary(snap,term,calc)});setError('')}catch(e){setError(String(e))}}
 return <><button className="secondary" onClick={()=>void save()}>Export printable summary</button>{error&&<p className="error">{error}</p>}</>;
}
export function parseSyllabus(input:string,date:string):string[][]{
 let unit='';const rows:string[][]=[];
 for(const line of input.replace(/^\uFEFF/,'').split(/\r?\n/)){
  const heading=/^\s*#{1,6}\s+(.+)$/.exec(line);
  if(heading){unit=heading[1].trim();continue}
  const title=line.replace(/^\s*(?:[-*]|\d+\.)\s*/,'').trim();
  if(title)rows.push(['',title,date,unit]);
 }
 return rows;
}
const fields:Record<string,string[]>={
 schedule:['code','date','time','kind'],attendance:['code','date','time','kind','status'],
 grades:['code','grade','source'],exam:['code','title','date','time'],topic:['code','title','date','unit'],
 flashcard:['code','title','date','answer','topic']
};
const unescapeIcs=(s:string)=>s.replace(/\\n/gi,'\n').replace(/\\([,;\\])/g,'$1');
const escapeIcs=(s:string)=>s.replace(/\\/g,'\\\\').replace(/\n/g,'\\n').replace(/,/g,'\\,').replace(/;/g,'\\;');
export function parseIcs(input:string,zone:string):Obj[]{
 const lines=input.replace(/\r?\n[ \t]/g,'').split(/\r?\n/);const out:Obj[]=[];let event:Obj|null=null;
 for(const line of lines){
  if(line==='BEGIN:VEVENT'){event={};continue}
  if(line==='END:VEVENT'&&event){if(!event.date)throw Error('An event has no supported DTSTART.');out.push(event);event=null;continue}
  if(!event)continue;
  const at=line.indexOf(':');if(at<0)continue;
  const key=line.slice(0,at),v=line.slice(at+1);
  if(key.startsWith('DTSTART')){
   const tz=/TZID=([^;:]+)/.exec(key)?.[1];
   if(tz&&tz!==zone)throw Error('Calendar timezone must match the profile timezone.');
   const m=/^(\d{4})(\d{2})(\d{2})(?:T(\d{2})(\d{2})(\d{2})?(Z)?)?$/.exec(v);
   if(!m)throw Error('Unsupported calendar date.');
   if(m[7]){
    const d=new Date(m[1]+'-'+m[2]+'-'+m[3]+'T'+(m[4]||'00')+':'+(m[5]||'00')+':'+(m[6]||'00')+'Z');
    const parts=new Intl.DateTimeFormat('en-CA',{timeZone:zone,year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',hourCycle:'h23'}).formatToParts(d);
    const p=(k:string)=>parts.find(x=>x.type===k)?.value||'';
    event.date=p('year')+'-'+p('month')+'-'+p('day');event.time=p('hour')+':'+p('minute');
   }else{event.date=m[1]+'-'+m[2]+'-'+m[3];event.time=(m[4]||'09')+':'+(m[5]||'00')}
  }else if(key==='SUMMARY')event.title=unescapeIcs(v);
  else if(key==='X-CAMPUSPILOT-CODE')event.code=unescapeIcs(v);
  else if(key==='X-CAMPUSPILOT-KIND')event.kind=v;
  else if(key==='RRULE')throw Error('Recurring ICS events need to be expanded before import.');
 }
 return out;
}
export function Exchange({snap,term,refresh,syllabus=false,initial='schedule',only}:{snap:Snapshot;term:string;profile:string;refresh:()=>Promise<void>;syllabus?:boolean;initial?:string;only?:string}){
 const [mode,setMode]=useState(syllabus?'topic':initial),[headers,setHeaders]=useState<string[]>([]),[raw,setRaw]=useState<string[][]>([]),[mapping,setMapping]=useState<Record<string,number>>({}),[preview,setPreview]=useState<Obj|null>(null),[err,setErr]=useState(''),[message,setMessage]=useState(''),[textMode,setTextMode]=useState(false),[textCourse,setTextCourse]=useState('');
 const zone=snap.profiles[0]?.timezone||'Asia/Kolkata';
 function reset(){setPreview(null);setMessage('');setErr('')}
 async function load(file?:File){reset();setRaw([]);setHeaders([]);setTextMode(false);if(!file)return;
  try{
   if(file.size>10_000_000)throw Error('Import is limited to 10 MB.');
   const text=await file.text();let h:string[],rows:string[][];
   if(/\.ics$/i.test(file.name)){
    const objs=parseIcs(text,zone);h=['code','title','date','time','kind'];rows=objs.map(o=>h.map(k=>String(o[k]||'')));
   }else if(syllabus&&/\.(txt|md)$/i.test(file.name)){
    h=['code','title','date','unit'];rows=parseSyllabus(text,today());setTextMode(true);
   }else{const parsed=parseCsv(text);h=parsed.shift()||[];rows=parsed}
   if(rows.length>10000)throw Error('Import is limited to 10,000 rows.');
   setHeaders(h);setRaw(rows);setMapping(Object.fromEntries(fields[mode].map(k=>[k,h.findIndex(x=>x.trim().toLowerCase()===k)])));
  }catch(e){setErr(String(e))}
 }
 const normalized=()=>raw.map(r=>Object.fromEntries(fields[mode].map(k=>[k,textMode&&k==='code'?textCourse:r[mapping[k]]||''])));
 async function inspect(commit:boolean){try{
  const result=await invoke<Obj>('import_exchange',{term,mode,rows:normalized(),confirmed:commit});
  if(commit){await refresh();setMessage('Imported '+String(result.inserted)+' rows. Skipped '+String(result.duplicates)+' duplicates.');setRaw([]);setPreview(null)}
  else setPreview(result);setErr('');
 }catch(e){setErr(String(e));setPreview(null)}}
 async function exportFile(format:'csv'|'ics'){
  try{
   const subjects=snap.subjects.filter(s=>s.term_id===term),code=(id:string|null)=>subjects.find(s=>s.id===id)?.code||'';
   const occ=snap.occurrences.filter(o=>subjects.some(s=>s.id===o.subject_id));
   let content='';
   if(format==='ics'){
    content=['BEGIN:VCALENDAR','VERSION:2.0','PRODID:-//CampusPilot//Academic schedule//EN',...occ.filter(o=>o.status!=='cancelled').flatMap(o=>['BEGIN:VEVENT','UID:'+o.id+'@campuspilot','DTSTAMP:'+new Date().toISOString().replace(/[-:]/g,'').replace(/\.\d{3}/,''),'DTSTART;TZID='+zone+':'+o.date.replace(/-/g,'')+'T'+o.time.replace(':','')+'00','SUMMARY:'+escapeIcs(code(o.subject_id)),'X-CAMPUSPILOT-CODE:'+escapeIcs(code(o.subject_id)),'X-CAMPUSPILOT-KIND:'+o.kind,'END:VEVENT']),'END:VCALENDAR'].join('\r\n');
   }else if(mode==='grades'){
    content=csv([fields.grades,...snap.grades.filter(g=>subjects.some(s=>s.id===g.subject_id)).map(g=>[code(g.subject_id),g.grade,g.source])]);
   }else if(mode==='schedule'||mode==='attendance'){
    const keys=fields[mode];content=csv([keys,...occ.map(o=>keys.map(k=>k==='code'?code(o.subject_id):o[k as keyof typeof o]))]);
   }else{
    content=csv([fields[mode],...snap.records.filter(r=>r.term_id===term&&r.kind===mode).map(r=>{
     let b:Obj={};try{b=JSON.parse(r.body)}catch{/* empty */}
     return fields[mode].map(k=>k==='code'?code(r.subject_id):k==='title'?r.title:k==='date'?r.date:b[k]);
    })]);
   }
   const saved=await invoke<boolean>('save_text',{name:'campuspilot-'+mode+'.'+format,format,content});setMessage(saved?'Export saved.':'Save cancelled.');setErr('');
  }catch(e){setErr(String(e))}
 }
 return <section className="card"><h3>{syllabus?'Syllabus import':only==='flashcard'?'Flashcard import and export':'Import and export'}</h3><div className="form-grid">
 <Field label="Record type"><select value={mode} onChange={e=>{setMode(e.target.value);setRaw([]);setHeaders([]);reset()}}>{Object.keys(fields).filter(k=>(!syllabus||k==='topic')&&(!only||k===only)).map(k=><option key={k}>{k}</option>)}</select></Field>
 <Field label="Select file"><input type="file" accept={syllabus?'.txt,.md,.csv':'.csv,.ics'} onChange={e=>void load(e.target.files?.[0])}/></Field></div>
 <div className="actions"><button className="secondary" onClick={()=>void exportFile('csv')}>Export CSV</button>{(mode==='schedule'||mode==='attendance')&&<button className="secondary" onClick={()=>void exportFile('ics')}>Export ICS</button>}{mode==='grades'&&<SummaryExport snap={snap} term={term}/>}</div>
 {!!raw.length&&<><h4>Map columns</h4><div className="form-grid">{textMode&&<Field label="Subject"><select value={textCourse} onChange={e=>{setTextCourse(e.target.value);setPreview(null)}}><option value="">Select a subject</option>{snap.subjects.filter(s=>s.term_id===term).map(s=><option key={s.id} value={s.code}>{s.name}</option>)}</select></Field>}{fields[mode].filter(k=>!textMode||k!=='code').map(k=><Field key={k} label={k}><select value={mapping[k]??-1} onChange={e=>{setMapping({...mapping,[k]:Number(e.target.value)});setPreview(null)}}><option value={-1}>Unmapped</option>{headers.map((h,i)=><option key={i} value={i}>{h||'Column '+(i+1)}</option>)}</select></Field>)}</div>
 <p>{raw.length} rows · First 5 shown</p>{normalized().slice(0,5).map((r,i)=><p key={i}>{Object.values(r).join(' · ')}</p>)}
 <button className="secondary" onClick={()=>void inspect(false)}>Validate preview</button></>}
 {preview&&<div className="result"><p>{String(preview.inserted)} new rows · {String(preview.duplicates)} duplicates will be skipped.</p><button className="primary" onClick={()=>void inspect(true)}>Confirm import</button></div>}
 {err&&<p className="error">{err}</p>}{message&&<p>{message}</p>}</section>
}
