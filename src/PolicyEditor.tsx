import {useState} from 'react';
import type {Policy} from './types';
import {example} from './types';
export function Field({label,children}:{label:string;children:React.ReactNode}){return <label className="field"><span>{label}</span>{children}</label>}
export function PolicyEditor({value,onChange}:{value:Policy;onChange:(p:Policy)=>void}){
 const [error,setError]=useState('');
 const a=value.attendance,g=value.grading;
 const setA=(v:Partial<typeof a>)=>onChange({...value,attendance:{...a,...v}});
 const setG=(v:Partial<typeof g>)=>onChange({...value,grading:{...g,...v}});
 const num=(s:string)=>s===''?null:Number(s);
 const setBand=(i:number,v:Partial<typeof g.bands[number]>)=>setG({bands:g.bands.map((b,j)=>i===j?{...b,...v}:b)});
 function importFile(file:File|undefined){if(!file)return;file.text().then(t=>{try{const p=JSON.parse(t);if(!p.attendance||!p.grading||!Array.isArray(p.grading.bands)||!Array.isArray(p.attendance.penalties)||typeof p.attendance.typeThresholds!=='object')throw Error();onChange(p);setError('')}catch{setError('This file is not a valid policy profile.')}})}
 function exportFile(){const url=URL.createObjectURL(new Blob([JSON.stringify(value,null,2)],{type:'application/json'}));const link=document.createElement('a');link.href=url;link.download='campuspilot-policy.json';link.click();URL.revokeObjectURL(url)}
 return <div className="policy-editor">
 <div className="actions"><button type="button" className="secondary" onClick={()=>onChange(example())}>Load editable example</button><label className="secondary file">Import profile<input type="file" accept=".json,application/json" onChange={e=>importFile(e.target.files?.[0])}/></label><button type="button" className="secondary" onClick={exportFile}>Export profile</button></div>
 {error&&<p className="error">{error}</p>}
 <h3>Attendance rules</h3><div className="form-grid">
 <Field label="Calculation scope"><select value={a.scope} onChange={e=>setA({scope:e.target.value as typeof a.scope})}><option value="subject">Per subject</option><option value="semester">Per semester</option><option value="both">Both</option></select></Field>
 {a.scope!=='semester'&&<Field label="Subject minimum (%)"><input type="number" min="0" max="100" step="any" value={a.subjectThreshold??''} onChange={e=>setA({subjectThreshold:num(e.target.value)})}/></Field>}
 {a.scope!=='subject'&&<Field label="Semester minimum (%)"><input type="number" min="0" max="100" step="any" value={a.semesterThreshold??''} onChange={e=>setA({semesterThreshold:num(e.target.value)})}/></Field>}
 <Field label="Excused absences"><select value={a.excused} onChange={e=>setA({excused:e.target.value as typeof a.excused})}><option value="exclude">Exclude from calculation</option><option value="present">Count as attended</option><option value="absent">Count as missed</option></select></Field>
 <Field label="Warning below (%) · optional"><input type="number" min="0" max="100" step="any" value={a.warningThreshold??''} onChange={e=>setA({warningThreshold:num(e.target.value)})}/></Field>
 {['lecture','lab','tutorial','other'].map(k=><Field key={k} label={k+' minimum (%) · optional'}><input type="number" min="0" max="100" step="any" value={a.typeThresholds[k]??''} onChange={e=>{const t={...a.typeThresholds};if(e.target.value==='')delete t[k];else t[k]=Number(e.target.value);setA({typeThresholds:t})}}/></Field>)}
 <Field label="Consequences of shortage"><input value={a.consequences} onChange={e=>setA({consequences:e.target.value})} placeholder="Institution’s stated consequences"/></Field>
 <label className="check"><input type="checkbox" checked={a.examEligibility} onChange={e=>setA({examEligibility:e.target.checked})}/> Predict exam eligibility</label>
 </div><h4>Grade penalties</h4>{a.penalties.map((p,i)=><div className="inline" key={i}><Field label="Below attendance (%)"><input type="number" min="0" max="100" step="any" value={p.below} onChange={e=>setA({penalties:a.penalties.map((x,j)=>j===i?{...x,below:Number(e.target.value)}:x)})}/></Field><Field label="Deduct grade points"><input type="number" min="0" step="any" value={p.gradePoints} onChange={e=>setA({penalties:a.penalties.map((x,j)=>j===i?{...x,gradePoints:Number(e.target.value)}:x)})}/></Field><button type="button" className="secondary" onClick={()=>setA({penalties:a.penalties.filter((_,j)=>j!==i)})}>Remove</button></div>)}
 <button type="button" className="secondary" onClick={()=>setA({penalties:[...a.penalties,{below:0,gradePoints:0}]})}>Add penalty range</button>
 <h3>Grading rules</h3><div className="form-grid">
 <Field label="Maximum GPA / CGPA"><input type="number" min="0.01" step="any" list="scales" value={g.maximum} onChange={e=>setG({maximum:Number(e.target.value)})}/><datalist id="scales">{[4,5,7,10].map(x=><option key={x} value={x}/>)}</datalist></Field>
 <Field label="Grading method"><select value={g.method} onChange={e=>setG({method:e.target.value as typeof g.method})}><option value="absolute">Absolute</option><option value="relative">Relative</option><option value="custom">Custom / entered grades</option></select></Field>
 <Field label="Minimum passing grade"><select value={g.passing} onChange={e=>setG({passing:e.target.value})}>{g.bands.map((b,i)=><option key={i} value={b.label}>{b.label}</option>)}</select></Field>
 <Field label="Failed courses"><select value={g.failed} onChange={e=>setG({failed:e.target.value as typeof g.failed})}><option value="zero">Include at zero points</option><option value="points">Include assigned points</option><option value="exclude">Exclude</option></select></Field>
 <Field label="Repeated courses / replacement"><select value={g.repeated} onChange={e=>setG({repeated:e.target.value as typeof g.repeated})}><option value="all">Count all attempts</option><option value="latest">Replace with latest</option><option value="highest">Replace with highest</option></select></Field>
 <Field label="Non-credit courses"><select value={g.nonCredit} onChange={e=>setG({nonCredit:e.target.value as typeof g.nonCredit})}><option value="exclude">Exclude</option><option value="include">Include when unweighted</option></select></Field>
 <Field label="Rounding"><select value={g.rounding} onChange={e=>setG({rounding:e.target.value as typeof g.rounding})}><option value="nearest">Nearest</option><option value="floor">Down</option><option value="ceil">Up</option><option value="none">None</option></select></Field>
 <Field label="Decimal places"><input type="number" min="0" max="6" value={g.decimals} onChange={e=>setG({decimals:Number(e.target.value)})}/></Field>
 <label className="check"><input type="checkbox" checked={g.creditWeighted} onChange={e=>setG({creditWeighted:e.target.checked})}/> Credit-weighted GPA</label>
 </div><h4>Grade table</h4><p className="muted">Enter your institution’s grade labels and points. Absolute grading also requires minimum marks (%).</p>
 <div className="bands"><div className="band head"><span>Grade</span><span>Points</span><span>Minimum %</span><span/></div>
 {g.bands.map((b,i)=><div className="band" key={i}><input aria-label="Grade label" value={b.label} onChange={e=>setBand(i,{label:e.target.value})}/><input aria-label="Grade points" type="number" min="0" max={g.maximum} step="any" value={b.points} onChange={e=>setBand(i,{points:Number(e.target.value)})}/><input aria-label="Minimum marks" type="number" min="0" max="100" step="any" value={b.minimum??''} onChange={e=>setBand(i,{minimum:num(e.target.value)})}/><button type="button" className="secondary" onClick={()=>setG({bands:g.bands.filter((_,j)=>j!==i)})}>×</button></div>)}</div>
 <button type="button" className="secondary" onClick={()=>setG({bands:[...g.bands,{label:'',points:0,minimum:null}]})}>Add grade</button>
 </div>
}
