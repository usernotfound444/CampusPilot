import {describe,expect,it} from 'vitest';
import {parseCsv,csv,csvCell,parseIcs,parseSyllabus,htmlText} from './exchange';
describe('academic interchange',()=>{
 it('round trips quotes, commas and multiline cells',()=>{
  const rows=[['code','title'],['CS1','A, "quoted"\nline']];
  expect(parseCsv(csv(rows))).toEqual(rows);
 });
 it('neutralizes spreadsheet formulas',()=>{
  for(const x of ['=1+1',' +cmd','@SUM','-2','\t=1'])expect(csvCell(x)).toMatch(/^'/);
 });
 it('escapes names in printable summaries',()=>expect(htmlText('<script>"&')).toBe('&lt;script&gt;&quot;&amp;'));
 it('rejects incomplete CSV',()=>expect(()=>parseCsv('a,"b')).toThrow());
 it('converts UTC calendar dates to the profile zone',()=>{
  const rows=parseIcs('BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20260105T033000Z\r\nSUMMARY:Math\r\nX-CAMPUSPILOT-CODE:M1\r\nEND:VEVENT\r\nEND:VCALENDAR','Asia/Kolkata');
  expect(rows[0]).toMatchObject({date:'2026-01-05',time:'09:00',code:'M1'});
 });
 it('rejects unsupported recurrence rather than silently dropping it',()=>expect(()=>parseIcs('BEGIN:VEVENT\nRRULE:FREQ=WEEKLY\nEND:VEVENT','Asia/Kolkata')).toThrow());
 it('previews Markdown units and topics',()=>expect(parseSyllabus('# Unit 1\n- Vectors\n- Matrices\n## Unit 2\n1. Limits','2026-01-05')).toEqual([
  ['','Vectors','2026-01-05','Unit 1'],['','Matrices','2026-01-05','Unit 1'],['','Limits','2026-01-05','Unit 2']
 ]));
});
