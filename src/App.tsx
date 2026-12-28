import {useCallback,useEffect,useState,type FormEvent,type ReactNode} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {LayoutDashboard,GraduationCap,CalendarDays,ClipboardCheck,ChartNoAxesCombined,Settings,BookOpen,Library,Timer,FileText,FlaskConical,Layers,Search,Plus,Menu,CalendarCheck,NotebookPen,Bell,ListTodo,PanelLeftClose,Target,BookText,ClipboardList} from 'lucide-react';
import {PolicyEditor,Field} from './PolicyEditor';
import {AttendanceSimulator,MarksSimulator} from './PolicyTools';
import {empty,example,today,percent,number,type Snapshot,type Policy,type Calculation,type Term,type Prediction} from './types';
import {Workspace,SearchPanel} from './Workspace';
import {Exchange} from './exchange';
import './style.css';

type Data=Record<string,unknown>;
type Page='Overview'|'Semesters & subjects'|'Attendance'|'Grades'|'Timetable'|'Examinations'|'Assignments'|'Study planner'|'Calendar'|'Reminders'|'Syllabus'|'Resources'|'PYQs'|'Flashcards'|'Laboratory records'|'Analytics'|'Backup'|'Settings'|'Goals'|'Notes'|'Assessments'|'Official results';
const groups:{name:string;items:[Page,typeof LayoutDashboard][]}[]=[
 {name:'Academics',items:[['Overview',LayoutDashboard],['Semesters & subjects',GraduationCap],['Attendance',CalendarCheck],['Grades',ChartNoAxesCombined],['Assessments',ClipboardList],['Official results',ClipboardCheck],['Timetable',CalendarDays],['Examinations',ClipboardCheck]]},
 {name:'Productivity',items:[['Assignments',ListTodo],['Study planner',Timer],['Calendar',CalendarDays],['Reminders',Bell]]},
 {name:'Learning',items:[['Syllabus',BookOpen],['Resources',Library],['PYQs',FileText],['Flashcards',Layers],['Laboratory records',FlaskConical],['Notes',BookText]]},
 {name:'System',items:[['Analytics',ChartNoAxesCombined],['Goals',Target],['Backup',NotebookPen],['Settings',Settings]]}
];
const workspacePages:Page[]=['Timetable','Examinations','Assignments','Study planner','Calendar','Reminders','Syllabus','Resources','PYQs','Flashcards','Laboratory records','Analytics','Backup','Goals','Notes','Assessments','Official results'];
const kindPages:Record<string,Page>={subject:'Semesters & subjects',assignment:'Assignments',exam:'Examinations',study:'Study planner',event:'Calendar',reminder:'Reminders',topic:'Syllabus',resource:'Resources',pyq:'PYQs',flashcard:'Flashcards',lab:'Laboratory records',goal:'Goals',note:'Notes',assessment:'Assessments',result:'Official results'};
const call=<T,>(cmd:string,args:Data={})=>invoke<T>(cmd,args);
const value=(v:unknown)=>v==null?'':String(v);
const policyOf=(snap:Snapshot,t:Term|undefined):Policy|undefined=>{const p=snap.policies.find(x=>x.id===t?.policy_id);try{return p?JSON.parse(p.body):undefined}catch{return undefined}};
const plusDate=(d:string,days:number)=>{const x=new Date(d+'T12:00:00');x.setDate(x.getDate()+days);return [x.getFullYear(),String(x.getMonth()+1).padStart(2,'0'),String(x.getDate()).padStart(2,'0')].join('-')};
function Modal({title,children,close}:{title:string;children:ReactNode;close:()=>void}){
 useEffect(()=>{const f=(e:KeyboardEvent)=>{if(e.key==='Escape')close()};window.addEventListener('keydown',f);return()=>window.removeEventListener('keydown',f)},[close]);
 return <div className="overlay"><section role="dialog" aria-modal="true" aria-label={title} className="modal"><header><h2>{title}</h2><button className="secondary" onClick={close} aria-label="Close">×</button></header>{children}</section></div>
}
function Button({children,onClick,secondary=false}:{children:ReactNode;onClick:()=>void;secondary?:boolean}){return <button className={secondary?'secondary':'primary'} onClick={onClick}>{children}</button>}

function TargetSimulator({term,subjects,policy}:{term:string;subjects:Snapshot['subjects'];policy:Policy}){
 const [inputs,setInputs]=useState({current:'',completed:'',remaining:'',target:'',expected:''}),[grades,setGrades]=useState<Record<string,string>>({}),[result,setResult]=useState<Data|null>(null),[error,setError]=useState('');
 async function calculate(){try{
  const values=Object.fromEntries(Object.entries(inputs).filter(([k])=>k!=='expected').map(([k,v])=>[k,Number(v)]));
  if(Object.values(inputs).slice(0,4).some(v=>v===''))throw Error('Enter all required values.');
  const scenarios=Object.entries(grades).filter(([,grade])=>grade).map(([subject,grade])=>({subject,grade}));
  setResult(await call<Data>('simulate',{term,...values,expected:inputs.expected===''?null:Number(inputs.expected),scenarios}));setError('');
 }catch(e){setError(String(e));setResult(null)}}
 return <Card title="CGPA target simulator"><div className="form-grid">{(['current','completed','remaining','target','expected'] as const).map(k=><Field key={k} label={{current:'Current CGPA',completed:'Completed credits',remaining:'Planned credits',target:'Target CGPA',expected:'Expected GPA for unallocated credits ? optional'}[k]}><input type="number" min="0" step="any" value={inputs[k]} onChange={e=>{setInputs({...inputs,[k]:e.target.value});setResult(null)}}/></Field>)}</div>
 <h4>Subject scenarios</h4><div className="form-grid">{subjects.map(s=><Field key={s.id} label={s.name+' ? '+s.credits+' credits'}><select value={grades[s.id]||''} onChange={e=>{setGrades({...grades,[s.id]:e.target.value});setResult(null)}}><option value="">Unallocated</option>{policy.grading.bands.map(b=><option key={b.label} value={b.label}>{b.label} ? {b.points}</option>)}</select></Field>)}</div>
 <Button onClick={()=>void calculate()}>Calculate forecast</Button>{error&&<p className="error">{error}</p>}{result&&<div className="result"><p>{result.feasible?'Feasible':'Not feasible'} ? Required future GPA {number(result.required as number|null)} ? Best case {number(result.bestCase as number|null)}</p><p>Expected projection {number(result.projected as number|null)} ? Subject scenario {number(result.scenarioProjected as number|null)}</p>{(result.contributions as Data[]||[]).map((c,i)=><small key={i}>{value(c.subject)} ? {value(c.weightedPoints)} weighted points</small>)}</div>}</Card>
}
const widgetNames=['Metrics','Quick actions','Today’s classes','Upcoming work','Academic progress'] as const;
type Widget=typeof widgetNames[number];
type Theme='dark'|'light'|'system';
function readWidgets(profile:string):Widget[]{
 try{const stored=JSON.parse(localStorage.getItem('widgets:'+profile)||'null');return Array.isArray(stored)?stored.filter((x:Widget)=>widgetNames.includes(x)): [...widgetNames]}catch{return [...widgetNames]}
}
function Card({title,children}:{title:string;children:ReactNode}){return <section className="card"><h3>{title}</h3>{children}</section>}
function Empty({children}:{children:ReactNode}){return <p className="empty">{children}</p>}
type FormSpec={key:string;label:string;type?:string;options?:[string,string][];required?:boolean;placeholder?:string};
function DataForm({spec,initial,submit,close}:{spec:FormSpec[];initial:Data;submit:(d:Data)=>Promise<void>;close:()=>void}){
 const [data,setData]=useState(initial),[error,setError]=useState(''),[busy,setBusy]=useState(false);
 async function send(e:FormEvent){e.preventDefault();setBusy(true);try{await submit(data);close()}catch(x){setError(String(x))}finally{setBusy(false)}}
 return <form onSubmit={send}><div className="form-grid">{spec.map(f=><Field key={f.key} label={f.label}>{f.options?<select required={f.required} value={value(data[f.key])} onChange={e=>setData({...data,[f.key]:e.target.value})}><option value="">Select</option>{f.options.map(([k,l])=><option key={k} value={k}>{l}</option>)}</select>:f.type==='checkbox'?<input type="checkbox" checked={!!data[f.key]} onChange={e=>setData({...data,[f.key]:e.target.checked})}/>:<input required={f.required} type={f.type||'text'} min={f.type==='number'?'0':undefined} step={f.type==='number'?'any':undefined} placeholder={f.placeholder} value={value(data[f.key])} onChange={e=>setData({...data,[f.key]:f.type==='number'?(e.target.value===''?null:Number(e.target.value)):e.target.value})}/>}</Field>)}</div>{error&&<p className="error">{error}</p>}<footer><button type="button" className="secondary" onClick={close}>Cancel</button><button disabled={busy} className="primary">Save</button></footer></form>
}
function Onboarding({done,profiles}:{done:(id:string)=>Promise<void>;profiles:Snapshot['profiles']}){
 const [step,setStep]=useState(0),[policy,setPolicy]=useState<Policy>(example),[confirmed,setConfirmed]=useState(false),[error,setError]=useState(''),[busy,setBusy]=useState(false);
 const year=new Date().getFullYear();
 const [data,setData]=useState<Data>({name:'',institution:'',department:'',degree:'',enrollment:year,graduation:year+4,timezone:'Asia/Kolkata',term:'Semester 1',academic_year:String(year),start_date:today(),end_date:plusDate(today(),120)});
 const fields:FormSpec[]=[{key:'name',label:'Student name',required:true},{key:'institution',label:'Institution',required:true},{key:'department',label:'Department',required:true},{key:'degree',label:'Degree',required:true},{key:'enrollment',label:'Enrollment year',type:'number',required:true},{key:'graduation',label:'Expected graduation year',type:'number',required:true},{key:'timezone',label:'Time zone',required:true}];
 async function finish(){setBusy(true);setError('');try{
  const id=await call<string>('create_profile',{data,policy});
  const snap=await call<Snapshot>('snapshot',{profile:id});
  await call('save_item',{kind:'term',data:{profile_id:id,policy_id:snap.policies[0].id,name:data.term,academic_year:data.academic_year,start_date:data.start_date,end_date:data.end_date}});
  await done(id);
 }catch(e){setError(String(e))}finally{setBusy(false)}}
 return <div className="welcome"><div className="brand-mark">✦</div><p className="eyebrow">CampusPilot · Setup {step+1} of 3</p><h1>{['Your academic profile','Institution policies','Your first semester'][step]}</h1><p className="muted">{['Set up a local profile to get started.','Review every rule against your institution’s published policy. The editable example is a starting point.','Set the dates for your current academic term.'][step]}</p>
 {step===0&&profiles.length>0&&<div className="actions">{profiles.map(p=><button key={p.id} className="secondary" onClick={()=>void done(p.id)}>{p.name} · {p.institution}{p.demo?' · Demo':''}</button>)}</div>}
 <form onSubmit={e=>{e.preventDefault();if(step<2)setStep(step+1);else void finish()}}>
 {step===0&&<div className="form-grid">{fields.map(f=><Field key={f.key} label={f.label}><input required type={f.type||'text'} value={value(data[f.key])} onChange={e=>setData({...data,[f.key]:f.type==='number'?Number(e.target.value):e.target.value})}/></Field>)}</div>}
 {step===1&&<><PolicyEditor value={policy} onChange={setPolicy}/><label className="check"><input type="checkbox" required checked={confirmed} onChange={e=>setConfirmed(e.target.checked)}/> I have reviewed these institution rules.</label></>}
 {step===2&&<div className="form-grid">{[{key:'term',label:'Semester name'},{key:'academic_year',label:'Academic year'},{key:'start_date',label:'Start date',type:'date'},{key:'end_date',label:'End date',type:'date'}].map(f=><Field key={f.key} label={f.label}><input required type={f.type||'text'} value={value(data[f.key])} onChange={e=>setData({...data,[f.key]:e.target.value})}/></Field>)}</div>}
 {error&&<p className="error">{error}</p>}<footer>{step>0&&<button type="button" className="secondary" onClick={()=>setStep(step-1)}>Back</button>}<button disabled={busy} className="primary">{step===2?'Create profile':'Continue'}</button></footer>
 </form></div>
}
function App(){
 const [snap,setSnap]=useState<Snapshot>(empty),[profile,setProfile]=useState(()=>localStorage.getItem('profile')||''),[term,setTerm]=useState(''),[page,setPage]=useState<Page>('Overview'),[calc,setCalc]=useState<Calculation|null>(null),[modal,setModal]=useState<string>(''),[edit,setEdit]=useState<Data>({}),[error,setError]=useState(''),[collapsed,setCollapsed]=useState(false),[policyDraft,setPolicyDraft]=useState<Policy>(example),[policyName,setPolicyName]=useState(''),[bind,setBind]=useState('');
 const refresh=useCallback(async(id:string)=>{const data=await call<Snapshot>('snapshot',{profile:id});setSnap({...empty,...data});if(id){const terms=data.terms||[];setTerm(old=>terms.some(t=>t.id===old)?old:(terms.find(t=>!t.archived)?.id||terms[0]?.id||''))}else setTerm('')},[]);
 const [theme,setTheme]=useState<Theme>(()=>{const t=localStorage.getItem('theme');return t==='light'||t==='system'?t:'dark'}),[widgets,setWidgets]=useState<Widget[]>(()=>readWidgets(profile)),[navQuery,setNavQuery]=useState(''),[quickKind,setQuickKind]=useState('');
 useEffect(()=>{const media=window.matchMedia('(prefers-color-scheme: light)');const apply=()=>{document.documentElement.dataset.theme=theme==='system'?(media.matches?'light':'dark'):theme};apply();media.addEventListener('change',apply);localStorage.setItem('theme',theme);return()=>media.removeEventListener('change',apply)},[theme]);
 useEffect(()=>{setWidgets(readWidgets(profile))},[profile]);
 useEffect(()=>{const onKey=(e:KeyboardEvent)=>{if(profile&&(e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();setModal('search')}};window.addEventListener('keydown',onKey);return()=>window.removeEventListener('keydown',onKey)},[profile]);
 function toggleWidget(w:Widget){const next=widgets.includes(w)?widgets.filter(x=>x!==w):[...widgets,w];setWidgets(next);localStorage.setItem('widgets:'+profile,JSON.stringify(next))}
 function quickAdd(page:Page,kind:string){setQuickKind(kind);setPage(page)}
 useEffect(()=>{refresh(profile).catch(e=>setError(String(e)))},[profile,refresh]);
 useEffect(()=>{if(!term){setCalc(null);return}let active=true;call<Calculation>('calculate',{term}).then(x=>{if(active)setCalc(x)}).catch(e=>{if(active){setCalc(null);setError(String(e))}});return()=>{active=false}},[term,snap]);
 const current=snap.terms.find(t=>t.id===term), policy=policyOf(snap,current), policyRow=snap.policies.find(p=>p.id===current?.policy_id);
 const subjects=snap.subjects.filter(s=>s.term_id===term), records=snap.records.filter(r=>!r.term_id||r.term_id===term);
 const close=()=>{setModal('');setError('')};

 useEffect(()=>{let mounted=true;call<string|null>('active_profile').then(async id=>{if(!mounted)return;if(id){localStorage.setItem('profile',id);setProfile(id)}else{const previous=localStorage.getItem('profile');if(previous){const data=await call<Snapshot>('snapshot',{profile:previous});if(data.profiles.length){await call('select_profile',{profile:previous});return}localStorage.removeItem('profile');setProfile('')}}}).catch(e=>setError(String(e)));return()=>{mounted=false}},[]);
 async function chooseProfile(id:string){try{await call('select_profile',{profile:id});localStorage.setItem('profile',id);setProfile(id);setPage('Overview');setTerm('');}catch(e){setError(String(e))}}
 async function createDemo(){
  try{const y=new Date().getFullYear();const id=await call<string>('create_profile',{data:{name:'Demo student',institution:'Example institution',department:'Engineering',degree:'B.Tech',enrollment:y,graduation:y+4,timezone:'Asia/Kolkata',demo:true},policy:example()});
   const data=await call<Snapshot>('snapshot',{profile:id});
   const tid=await call<string>('save_item',{kind:'term',data:{profile_id:id,policy_id:data.policies[0].id,name:'Demo semester',academic_year:String(y),start_date:plusDate(today(),-30),end_date:plusDate(today(),90)}});
   const sid=await call<string>('save_item',{kind:'subject',data:{term_id:tid,name:'Engineering Mathematics',code:'DEMO101',credits:4,kind:'theory',instructor:'',threshold:null}});
   for(let i=0;i<10;i++){const date=plusDate(today(),-i-1);await call('save_item',{kind:'occurrence',data:{subject_id:sid,occurrence_key:date+'|09:00|lecture',date,time:'09:00',kind:'lecture',status:i<8?'present':'absent'}})}
   await chooseProfile(id);
  }catch(e){setError(String(e))}
 }
 async function save(kind:string,d:Data){await call('save_item',{kind,data:d});await refresh(profile)}
 const open=(m:string,d:Data={})=>{setEdit(d);setModal(m);setError('')};
 const policyLabel=policyRow?policyRow.name+' · v'+policyRow.version:'No policy selected';
 const subjectOptions:[string,string][]=subjects.map(s=>[s.id,s.name]);
 const subjectSpec:FormSpec[]=[{key:'name',label:'Subject name',required:true},{key:'code',label:'Course code',required:true},{key:'credits',label:'Credits',type:'number',required:true},{key:'kind',label:'Course type',options:['theory','lab','tutorial','project','elective','workshop','internship'].map(x=>[x,x]),required:true},{key:'instructor',label:'Instructor'},{key:'threshold',label:'Attendance override (%)',type:'number'}];
 const termSpec:FormSpec[]=[{key:'name',label:'Semester name',required:true},{key:'academic_year',label:'Academic year',required:true},{key:'start_date',label:'Start date',type:'date',required:true},{key:'end_date',label:'End date',type:'date',required:true},{key:'policy_id',label:'Policy version',options:snap.policies.map(p=>[p.id,p.name+' · v'+p.version]),required:true},{key:'schedule_complete',label:'Class schedule is complete',type:'checkbox'},{key:'archived',label:'Archived',type:'checkbox'}];
 const occurrenceSpec:FormSpec[]=[{key:'subject_id',label:'Subject',options:subjectOptions,required:true},{key:'date',label:'Class date',type:'date',required:true},{key:'time',label:'Start time',type:'time',required:true},{key:'kind',label:'Session type',options:['lecture','lab','tutorial','other'].map(x=>[x,x]),required:true},{key:'status',label:'Attendance',options:['unrecorded','present','absent','excused','cancelled'].map(x=>[x,x]),required:true}];
 async function saveOccurrence(d:Data){const key=[d.date,d.time,d.kind].join('|');await save('occurrence',{...d,occurrence_key:edit.occurrence_key||key})}
 function addSubject(){open('subject',{term_id:term,credits:0,kind:'theory',instructor:'',threshold:null})}
 function addTerm(){open('term',{profile_id:profile,policy_id:policyRow?.id||snap.policies.at(-1)?.id,start_date:today(),end_date:plusDate(today(),120),archived:false,schedule_complete:false})}
 function addOccurrence(){open('occurrence',{subject_id:subjects[0]?.id,date:today(),time:'09:00',kind:'lecture',status:'unrecorded'})}
 async function savePolicy(){try{const id=await call<string>('save_policy',{profile,name:policyName,policy:policyDraft});await refresh(profile);setBind(id);setModal('bind')}catch(e){setError(String(e))}}
 const metrics=calc&&calc.conducted>0?calc.attended/calc.conducted*100:null;
 const currentOcc=snap.occurrences.filter(o=>subjects.some(s=>s.id===o.subject_id)).sort((a,b)=>(a.date+a.time).localeCompare(b.date+b.time));
 const showPrediction=(p:Prediction|null)=>!p?<span className="muted">No subject threshold</span>:<><strong>{percent(p.percentage)}</strong><span className={'pill '+(p.eligible===false?'warn':'')}>{p.eligible===null?'No records':p.eligible?'Meets target':'Below target'}</span><small>Additional absences {p.maxAbsences===null?'unlimited':p.maxAbsences} · Recovery {p.recovery===null?'impossible at 100%':p.recovery+' consecutive classes'} · {p.recoveryPossible===null?'schedule incomplete':p.recoveryPossible?'within schedule':'beyond remaining schedule'}</small></>;

 return <>{!profile?<div className="setup"><div className="setup-inner"><Onboarding done={chooseProfile} profiles={snap.profiles}/><div className="actions demo-action"><button className="secondary" onClick={()=>void createDemo()}>Create synthetic demo profile</button>{error&&<p className="error">{error}</p>}</div></div></div>:<div className={'shell '+(collapsed?'collapsed':'')}>
 <aside><div className="brand"><div className="brand-mark">✦</div>{!collapsed&&<div><b>CampusPilot</b><small>Academic workspace</small></div>}</div>
 <nav>{!collapsed&&<input aria-label="Filter navigation" placeholder="Filter navigation" value={navQuery} onChange={e=>setNavQuery(e.target.value)}/>}{groups.map(g=><div className="nav-group" key={g.name}>{!collapsed&&<p>{g.name}</p>}{g.items.filter(([p])=>collapsed||p.toLowerCase().includes(navQuery.toLowerCase())).map(([p,Icon])=><button title={p} key={p} className={page===p?'active':''} onClick={()=>{setQuickKind('');setPage(p);setError('')}}><Icon size={18}/>{!collapsed&&p}</button>)}</div>)}</nav></aside>
 <main><div className="topbar"><button className="icon" onClick={()=>setCollapsed(!collapsed)}>{collapsed?<Menu size={20}/>:<PanelLeftClose size={20}/>}</button><div className="top-title">{snap.profiles[0]?.institution||'Academic workspace'}</div><select aria-label="Semester" value={term} onChange={e=>setTerm(e.target.value)}>{snap.terms.map(t=><option key={t.id} value={t.id}>{t.name}{t.archived?' · archived':''}</option>)}</select><button className="secondary" onClick={()=>open('search')}><Search size={16}/> Search</button></div>
 <div className="content"><p className="eyebrow">CampusPilot / {page}</p><div className="page-head"><div><h1>{page}</h1><p className="muted">{current?.name||'Create a semester'} · {policyLabel}</p></div>
 {page==='Semesters & subjects'&&<Button onClick={addTerm}><Plus size={16}/> Semester</Button>}
 {(page==='Attendance'||page==='Timetable')&&<Button onClick={addOccurrence}><Plus size={16}/> Class record</Button>}</div>
 {error&&<p role="alert" className="error">{error}</p>}
 {page==='Overview'&&<>{widgets.includes('Metrics')&&<div className="stats"><Card title="Attendance"><div className="stat">{percent(metrics)}</div><small>{calc?.attended??0} attended / {calc?.conducted??0} conducted</small></Card><Card title="SGPA from entered grades"><div className="stat">{number(calc?.sgpa)}</div><small>Entered grades</small></Card><Card title="CGPA from entered grades"><div className="stat">{number(calc?.cgpa)}</div><small>Compatible policies only</small></Card><Card title="Study time"><div className="stat">{records.filter(r=>r.kind==='study').reduce((n,r)=>{try{const b=JSON.parse(r.body);return n+(b.status==='completed'?Number(b.minutes||0):0)}catch{return n}},0)/60} h</div><small>Recorded this semester</small></Card></div>}
 {widgets.includes('Quick actions')&&<Card title="Quick actions"><div className="actions"><Button onClick={addOccurrence}>Mark attendance</Button><Button secondary onClick={addSubject}>Add subject</Button><Button secondary onClick={()=>quickAdd('Assignments','assignment')}>Add assignment</Button><Button secondary onClick={()=>quickAdd('Examinations','exam')}>Add exam</Button><Button secondary onClick={()=>setPage('Study planner')}>Log study</Button></div></Card>}
 {widgets.includes('Today’s classes')&&<Card title="Today’s classes">{currentOcc.filter(o=>o.date===today()).length?currentOcc.filter(o=>o.date===today()).map(o=><p key={o.id}>{o.time} · {subjects.find(s=>s.id===o.subject_id)?.name} · {o.status}</p>):<Empty>No classes recorded for today.</Empty>}</Card>}
 {widgets.includes('Upcoming work')&&<Card title="Upcoming work">{records.filter(r=>['assignment','exam','lab'].includes(r.kind)&&r.date>=today()).sort((a,b)=>a.date.localeCompare(b.date)).map(r=><p key={r.id}>{r.date} · {r.title}</p>)}{!records.some(r=>['assignment','exam','lab'].includes(r.kind)&&r.date>=today())&&<Empty>No upcoming deadlines.</Empty>}</Card>}
 {widgets.includes('Academic progress')&&<Card title="Academic progress"><p>Subjects below target · {calc?.subjects.filter(s=>s.prediction?.eligible===false).map(s=>s.name).join(', ')||'None recorded'}</p><p>Next class · {(()=>{const now=new Date(),next=currentOcc.find(o=>o.status==='unrecorded'&&new Date(o.date+'T'+o.time+':00')>=now);return next?next.date+' '+next.time+' · '+subjects.find(s=>s.id===next.subject_id)?.name:'None scheduled'})()}</p><p>Syllabus · {records.filter(r=>r.kind==='topic'&&(()=>{try{return ['studied','revised','practiced','confident'].includes(JSON.parse(r.body).status)}catch{return false}})()).length} of {records.filter(r=>r.kind==='topic').length} topics studied</p><h4>Recent dated activity</h4>{[...records].filter(r=>r.date<=today()).sort((a,b)=>b.date.localeCompare(a.date)).slice(0,4).map(r=><p key={r.id}>{r.date} · {r.title}</p>)}</Card>}</>}
 {page==='Semesters & subjects'&&<><Card title="Semesters">{snap.terms.map(t=><div className="row" key={t.id}><span><b>{t.name}</b><small>{t.start_date} – {t.end_date}</small></span><Button secondary onClick={()=>open('term',{...t,archived:!!t.archived,schedule_complete:!!t.schedule_complete})}>Edit</Button></div>)}</Card>
 <Card title="Subjects"><div className="actions"><Button onClick={addSubject}>Add subject</Button></div>{subjects.map(s=><div className="row" key={s.id}><span><b>{s.name}</b><small>{s.code} · {s.credits} credits · {s.kind}</small></span><Button secondary onClick={()=>open('subject',{...s})}>Edit</Button></div>)}{!subjects.length&&<Empty>No subjects yet.</Empty>}</Card></>}
 {page==='Attendance'&&<><Card title="Policy estimates"><p>{policyLabel} · {policy?.attendance.scope} · {policy?.attendance.consequences||'No consequences recorded'}</p>{calc?.semester&&<div className="row"><span>Semester · {policy?.attendance.semesterThreshold}%</span>{showPrediction(calc.semester)}</div>}
 {calc?.subjects.map(s=><div className="result" key={s.id}><b>{s.name} {s.threshold!==null&&'· '+s.threshold+'%'}</b>{showPrediction(s.prediction)}{s.types.map(t=><small key={t.kind}>{t.kind} · {t.threshold}% · {percent(t.prediction.percentage)}</small>)}{s.penalty>0&&<small>Estimated deduction {s.penalty} points</small>}</div>)}</Card>
 {calc&&<Card title="Attendance simulation"><AttendanceSimulator calc={calc}/></Card>}
 <Card title="Class history">{currentOcc.map(o=><div className="row" key={o.id}><span>{o.date} {o.time} · {subjects.find(s=>s.id===o.subject_id)?.name}<small>{o.kind} · {o.status}</small></span><Button secondary onClick={()=>open('occurrence',{...o})}>Correct</Button></div>)}{!currentOcc.length&&<Empty>No class records yet.</Empty>}</Card></>}
 {page==='Grades'&&<><div className="stats"><Card title="SGPA from entered grades"><div className="stat">{number(calc?.sgpa)}</div></Card><Card title="Predicted SGPA"><div className="stat">{number(calc?.predictedSgpa)}</div></Card><Card title="CGPA from entered grades"><div className="stat">{number(calc?.cgpa)}</div>{calc?.compatible===false&&<small>Policies differ. A conversion rule is required.</small>}</Card></div>
 <Card title="Course grades">{subjects.map(s=><div className="row" key={s.id}><span><b>{s.name}</b><small>{snap.grades.filter(g=>g.subject_id===s.id).map(g=>g.source+': '+g.grade).join(' · ')||'No grades entered'}</small></span><Button secondary onClick={()=>open('grade',{subject_id:s.id,source:'official',course_key:s.code})}>Enter grade</Button></div>)}</Card>
 <Exchange snap={snap} term={term} profile={profile} refresh={()=>refresh(profile)} initial="grades"/>
 {policy&&<Card title="Grade estimate from marks"><MarksSimulator term={term} policy={policy}/></Card>}
 {policy&&<TargetSimulator term={term} subjects={subjects} policy={policy}/>}</>}
 {workspacePages.includes(page)&&<Workspace key={page+term} page={page} snap={snap} term={term} profile={profile} refresh={()=>refresh(profile)} choose={chooseProfile} initialKind={quickKind} clearQuick={()=>setQuickKind('')} occurrence={o=>open('occurrence',{...o})}/>}
 {page==='Settings'&&<><Card title="Academic policies"><p>Save a new version for future semesters. Existing semesters retain their policy until you confirm recalculation.</p><div className="actions"><Button onClick={()=>{setPolicyDraft(policy?structuredClone(policy):example());setPolicyName('');setModal('policy')}}>Create policy version</Button><Button secondary onClick={()=>setModal('bind')}>Apply to semester</Button></div>{snap.policies.map(p=><p key={p.id}>{p.name} · v{p.version}</p>)}</Card>
 <Card title="Appearance"><Field label="Theme"><select value={theme} onChange={e=>setTheme(e.target.value as Theme)}>{(['dark','light','system'] as const).map(t=><option key={t}>{t}</option>)}</select></Field><h4>Overview widgets</h4>{widgetNames.map(w=><label className="check" key={w}><input type="checkbox" checked={widgets.includes(w)} onChange={()=>toggleWidget(w)}/>{w}</label>)}<small>Use Ctrl+K to search academic records.</small></Card>
 <Card title="Profiles"><p>{snap.profiles[0]?.name} · {snap.profiles[0]?.institution}</p><Button secondary onClick={()=>{call('select_profile',{profile:null}).then(()=>{localStorage.removeItem('profile');setProfile('');setSnap(empty)}).catch(e=>setError(String(e)))}}>Set up another profile</Button></Card></>}
 </div></main></div>}
 {modal==='subject'&&<Modal title="Subject" close={close}><DataForm spec={subjectSpec} initial={edit} submit={d=>save('subject',d)} close={close}/></Modal>}
 {modal==='term'&&<Modal title="Semester" close={close}>{!!edit.id&&<p className="muted">Change the policy through Settings after confirming recalculation.</p>}<DataForm spec={termSpec.filter(f=>!edit.id||f.key!=='policy_id')} initial={edit} submit={d=>save('term',d)} close={close}/></Modal>}
 {modal==='occurrence'&&<Modal title="Class occurrence" close={close}><DataForm spec={occurrenceSpec} initial={edit} submit={saveOccurrence} close={close}/></Modal>}
 {modal==='grade'&&<Modal title="Course grade" close={close}><DataForm initial={edit} spec={[{key:'source',label:'Result source',options:[['official','Official entered result'],['prediction','Prediction']],required:true},{key:'grade',label:'Grade',options:(policy?.grading.bands||[]).map(b=>[b.label,b.label+' · '+b.points]),required:true},{key:'course_key',label:'Course identity for repeats',required:true}]} submit={d=>save('grade',d)} close={close}/></Modal>}
 {modal==='policy'&&<Modal title="New policy version" close={close}><Field label="Policy name"><input value={policyName} onChange={e=>setPolicyName(e.target.value)}/></Field><PolicyEditor value={policyDraft} onChange={setPolicyDraft}/>{error&&<p className="error">{error}</p>}<footer><Button onClick={()=>void savePolicy()}>Save new version</Button></footer></Modal>}
 {modal==='bind'&&<Modal title="Apply policy to semester" close={close}><p>Recalculating changes predictions and calculated results for this semester. Official grades remain as entered.</p><Field label="Policy version"><select value={bind} onChange={e=>setBind(e.target.value)}><option value="">Select a version</option>{snap.policies.map(p=><option key={p.id} value={p.id}>{p.name} · v{p.version}</option>)}</select></Field><footer><Button onClick={()=>{if(!bind||!term)return;if(window.confirm('Recalculate this semester using the selected policy?'))call('bind_policy',{term,policyId:bind,confirmed:true}).then(async()=>{await refresh(profile);close()}).catch(e=>setError(String(e)))}}>Confirm recalculation</Button></footer>{error&&<p className="error">{error}</p>}</Modal>}
 {modal==='search'&&<Modal title="Search academic records" close={close}><SearchPanel profile={profile} select={r=>{if(r.term_id)setTerm(r.term_id);setPage(kindPages[r.kind]||'Overview');close()}}/></Modal>}
 </>;
}
export default App;
