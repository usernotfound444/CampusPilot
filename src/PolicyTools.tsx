import {useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {Field} from './PolicyEditor';
import type {Prediction,Policy,Calculation} from './types';
export function AttendanceSimulator({calc}:{calc:Calculation}){
 const [id,setId]=useState(''),[remaining,setRemaining]=useState(5),[present,setPresent]=useState(5),[result,setResult]=useState<Prediction|null>(null),[error,setError]=useState('');
 const s=calc.subjects.find(x=>x.id===id);
 async function run(){try{if(!s||s.threshold===null)throw Error('Select a subject with a threshold.');setResult(await invoke<Prediction>('attendance_simulation',{p:s.attended,h:s.conducted,threshold:s.threshold,remaining,futurePresent:present}));setError('')}catch(e){setError(String(e))}}
 return <div><div className="form-grid"><Field label="Subject"><select value={id} onChange={e=>{setId(e.target.value);setResult(null)}}><option value="">Select subject</option>{calc.subjects.filter(x=>x.threshold!==null).map(x=><option key={x.id} value={x.id}>{x.name}</option>)}</select></Field>
 <Field label="Future classes"><input type="number" min="0" value={remaining} onChange={e=>setRemaining(Number(e.target.value))}/></Field><Field label="Classes to attend"><input type="number" min="0" max={remaining} value={present} onChange={e=>setPresent(Number(e.target.value))}/></Field></div>
 <button className="primary" onClick={()=>void run()}>Simulate attendance</button>{result&&<p>Projected attendance {result.projected?.toFixed(2)??'—'}% · {result.eligible?'Currently meets target':'Current target unmet'}</p>}{error&&<p className="error">{error}</p>}</div>
}
export function MarksSimulator({term,policy}:{term:string;policy:Policy}){
 const [marks,setMarks]=useState(0),[result,setResult]=useState(''),[error,setError]=useState('');
 if(policy.grading.method!=='absolute')return <p className="muted">Enter grades from your institution for relative or custom grading.</p>;
 return <div className="form-grid"><Field label="Marks (%)"><input type="number" min="0" max="100" step="any" value={marks} onChange={e=>setMarks(Number(e.target.value))}/></Field><button className="primary" onClick={()=>invoke<string>('grade_from_marks',{term,marks}).then(x=>{setResult(x);setError('')}).catch(e=>setError(String(e)))}>Estimate grade</button>{result&&<p>Predicted grade · {result}</p>}{error&&<p className="error">{error}</p>}</div>
}
