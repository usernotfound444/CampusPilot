export interface AttendancePolicy {scope:'subject'|'semester'|'both';subjectThreshold:number|null;semesterThreshold:number|null;typeThresholds:Record<string,number>;excused:'exclude'|'present'|'absent';warningThreshold:number|null;consequences:string;examEligibility:boolean;penalties:{below:number;gradePoints:number}[]}
export interface GradeBand {label:string;points:number;minimum:number|null}
export interface GradingPolicy {maximum:number;method:'absolute'|'relative'|'custom';bands:GradeBand[];passing:string;creditWeighted:boolean;failed:'zero'|'points'|'exclude';repeated:'all'|'latest'|'highest';nonCredit:'exclude'|'include';rounding:'nearest'|'floor'|'ceil'|'none';decimals:number}
export interface Policy {attendance:AttendancePolicy;grading:GradingPolicy}
export interface Profile {id:string;name:string;institution:string;department:string;degree:string;enrollment:number;graduation:number;timezone:string;demo:number}
export interface PolicyRow {id:string;version:number;name:string;body:string;profile_id:string}
export interface Term {id:string;profile_id:string;policy_id:string;name:string;academic_year:string;start_date:string;end_date:string;archived:number;schedule_complete:number}
export interface Subject {id:string;term_id:string;name:string;code:string;credits:number;kind:string;instructor:string;threshold:number|null}
export interface Occurrence {id:string;subject_id:string;occurrence_key:string;date:string;time:string;kind:string;status:string}
export interface Grade {id:string;subject_id:string;grade:string;source:'official'|'prediction';course_key:string}
export interface RecordItem {id:string;profile_id:string;term_id:string|null;subject_id:string|null;kind:string;title:string;body:string;date:string}
export interface ExtraRow {id:string;body:string;term_id?:string;subject_id?:string;occurrence_id?:string;rule_id?:string;duration?:number;room?:string;card_id?:string;rating?:string;next_date?:string;record_id?:string;due?:string;state?:string;snooze_until?:string;error?:string;path?:string;storage?:string;filename?:string}
export interface Snapshot {profiles:Profile[];policies:PolicyRow[];terms:Term[];subjects:Subject[];occurrences:Occurrence[];grades:Grade[];records:RecordItem[];rules?:ExtraRow[];classDetails?:ExtraRow[];revisions?:ExtraRow[];deliveries?:ExtraRow[];attachments?:ExtraRow[]}
export interface Prediction {attended:number;conducted:number;percentage:number|null;eligible:boolean|null;maxAbsences:number|null;recovery:number|null;recoveryPossible:boolean|null;projected:number|null;remaining:number|null}
export interface Calculation {subjects:{id:string;name:string;threshold:number|null;prediction:Prediction|null;types:{kind:string;threshold:number;prediction:Prediction}[];attended:number;conducted:number;penalty:number}[];attended:number;conducted:number;semester:Prediction|null;sgpa:number|null;predictedSgpa:number|null;cgpa:number|null;compatible:boolean;policy:Policy}
export const empty:Snapshot={profiles:[],policies:[],terms:[],subjects:[],occurrences:[],grades:[],records:[]};
export const example=():Policy=>({attendance:{scope:'subject',subjectThreshold:85,semesterThreshold:null,typeThresholds:{},excused:'exclude',warningThreshold:null,consequences:'',examEligibility:true,penalties:[]},grading:{maximum:10,method:'custom',bands:[{label:'O',points:10,minimum:null},{label:'A',points:9,minimum:null},{label:'B',points:8,minimum:null},{label:'C',points:7,minimum:null},{label:'D',points:6,minimum:null},{label:'P',points:5,minimum:null},{label:'F',points:0,minimum:null}],passing:'P',creditWeighted:true,failed:'zero',repeated:'all',nonCredit:'exclude',rounding:'nearest',decimals:2}});
export const today=()=>{const d=new Date();return [d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-')};
export const percent=(n:number|null|undefined)=>n==null?'—':n.toFixed(2)+'%';
export const number=(n:number|null|undefined)=>n==null?'—':n.toFixed(2);
