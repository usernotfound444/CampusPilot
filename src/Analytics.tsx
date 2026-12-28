import {useEffect,useMemo,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {ResponsiveContainer,BarChart,Bar,LineChart,Line,XAxis,YAxis,CartesianGrid,Tooltip,Legend} from 'recharts';
import {type Snapshot,type Calculation,type Policy} from './types';
const b=(s:string):Record<string,unknown>=>{try{return JSON.parse(s)||{}}catch{return {}}};
export function Analytics({snap,term}:{snap:Snapshot;term:string}){
 const [scope,setScope]=useState('semester'),[from,setFrom]=useState(''),[until,setUntil]=useState('');
 const [history,setHistory]=useState<{name:string;sgpa:number|null;cgpa:number|null}[]>([]),[error,setError]=useState('');
 useEffect(()=>{let active=true;Promise.all(snap.terms.map(async t=>{const c=await invoke<Calculation>('calculate',{term:t.id});return {name:t.name,sgpa:c.sgpa,cgpa:c.cgpa}})).then(v=>{if(active)setHistory(v)}).catch(e=>{if(active)setError(String(e))});return()=>{active=false}},[snap]);
 const data=useMemo(()=>{
  const subjects=snap.subjects.filter(s=>scope==='all'||s.term_id===term);
  const records=snap.records.filter(r=>(scope==='all'||!r.term_id||r.term_id===term)&&(!from||r.date>=from)&&(!until||r.date<=until));
  const policies=new Map(snap.policies.map(p=>{try{return [p.id,(JSON.parse(p.body) as Policy).attendance.excused] as const}catch{return [p.id,'exclude'] as const}}));
  const terms=new Map(snap.terms.map(t=>[t.id,policies.get(t.policy_id)||'exclude']));
  const rules=new Map(subjects.map(s=>[s.id,terms.get(s.term_id)||'exclude']));
  type Count={present:number;total:number};
  const bySubject=new Map<string,Count>(),byDay=new Map<string,Count>();
  function add(map:Map<string,Count>,key:string,present:boolean){const c=map.get(key)||{present:0,total:0};c.total++;if(present)c.present++;map.set(key,c)}
  for(const o of snap.occurrences){const rule=rules.get(o.subject_id);if(!rule||from&&o.date<from||until&&o.date>until)continue;
   const present=o.status==='present'||o.status==='excused'&&rule==='present';
   if(!present&&o.status!=='absent'&&!(o.status==='excused'&&rule==='absent'))continue;
   add(bySubject,o.subject_id,present);add(byDay,o.date,present);
  }
  const percent=(c?:Count)=>c?100*c.present/c.total:null;
  const attendance=subjects.map(s=>({name:s.name,attendance:percent(bySubject.get(s.id))})).filter(x=>x.attendance!==null);
  const trends=[...byDay.keys()].sort().map(date=>({date,attendance:percent(byDay.get(date))}));
  const study=subjects.map(s=>({name:s.name,hours:records.filter(r=>r.kind==='study'&&r.subject_id===s.id&&b(r.body).status==='completed').reduce((n,r)=>n+Number(b(r.body).minutes||0)/60,0)})).filter(x=>x.hours>0);
  const marks=records.filter(r=>r.kind==='assessment'&&b(r.body).obtained!=null).map(r=>({name:r.title,marks:100*Number(b(r.body).obtained)/Number(b(r.body).maximum)}));
  const days=[...new Set(records.map(r=>r.date))].sort().map(date=>({date,hours:records.filter(r=>r.date===date&&r.kind==='study'&&b(r.body).status==='completed').reduce((n,r)=>n+Number(b(r.body).minutes||0)/60,0),work:records.filter(r=>r.date===date&&['assignment','exam','lab'].includes(r.kind)&&b(r.body).status!=='completed').length}));
  const topics=records.filter(r=>r.kind==='topic'),assign=records.filter(r=>r.kind==='assignment');
  const progress=subjects.map(s=>{const ts=topics.filter(r=>r.subject_id===s.id),as=assign.filter(r=>r.subject_id===s.id);return {name:s.name,syllabus:ts.length?100*ts.filter(r=>['studied','revised','practiced','confident'].includes(String(b(r.body).status))).length/ts.length:null,assignments:as.length?100*as.filter(r=>b(r.body).status==='completed').length/as.length:null}}).filter(x=>x.syllabus!==null||x.assignments!==null);
  return {attendance,trends,progress,study,marks,days,topics:topics.length,topicDone:topics.filter(r=>['studied','revised','practiced','confident'].includes(String(b(r.body).status))).length,assign:assign.length,assigned:assign.filter(r=>b(r.body).status==='completed').length};
 },[snap,term,scope,from,until]);
 return <><section className="card"><h3>Analytics filters</h3><div className="form-grid"><label className="field">Scope<select value={scope} onChange={e=>setScope(e.target.value)}><option value="semester">Selected semester</option><option value="all">All semesters</option></select></label><label className="field">From<input type="date" value={from} onChange={e=>setFrom(e.target.value)}/></label><label className="field">Until<input type="date" value={until} onChange={e=>setUntil(e.target.value)}/></label></div><small>Attendance uses the policy for each semester. Date filters apply to activity charts.</small></section>
 <div className="stats"><section className="card"><h3>Syllabus</h3><div className="stat">{data.topicDone}/{data.topics}</div><small>Topics studied or later</small></section><section className="card"><h3>Assignments</h3><div className="stat">{data.assigned}/{data.assign}</div><small>Completed</small></section></div>
 {[
  {title:'Subject attendance (%)',rows:data.attendance,x:'name',keys:['attendance']},
  {title:'Daily attendance trend (%)',rows:data.trends,x:'date',keys:['attendance']},
  {title:'Subject completion (%)',rows:data.progress,x:'name',keys:['syllabus','assignments']},
  {title:'Study hours by subject',rows:data.study,x:'name',keys:['hours']},
  {title:'Assessment marks (%)',rows:data.marks,x:'name',keys:['marks']},
  {title:'Daily study hours and workload',rows:data.days,x:'date',keys:['hours','work']}
 ].map(c=><section className="card" key={c.title}><h3>{c.title}</h3>{c.rows.length?<div className="chart"><ResponsiveContainer width="100%" height="100%"><BarChart data={c.rows}><CartesianGrid stroke="#304055"/><XAxis dataKey={c.x} stroke="#a9b9cd"/><YAxis stroke="#a9b9cd"/><Tooltip/><Legend/>{c.keys.map((k,i)=><Bar key={k} dataKey={k} fill={i?'#80a8ff':'#50d8bb'}/>)}</BarChart></ResponsiveContainer></div>:<p className="empty">No matching records.</p>}</section>)}
 <section className="card"><h3>Semester GPA history</h3>{history.length?<div className="chart"><ResponsiveContainer width="100%" height="100%"><LineChart data={history}><CartesianGrid stroke="#304055"/><XAxis dataKey="name" stroke="#a9b9cd"/><YAxis stroke="#a9b9cd"/><Tooltip/><Legend/><Line dataKey="sgpa" stroke="#50d8bb"/><Line dataKey="cgpa" stroke="#80a8ff"/></LineChart></ResponsiveContainer></div>:<p className="empty">No semester results.</p>}<small>GPA values use each semester’s stored policy. Incompatible cumulative scales are withheld.</small></section>
 {error&&<p className="error">{error}</p>}</>
}
