import {describe,expect,it} from 'vitest';
import {example,number,percent,today} from './types';

describe('academic display helpers',()=>{
 it('keeps example policies independent',()=>{
  const a=example(),b=example();
  a.attendance.subjectThreshold=91.5;
  a.grading.bands[0].points=8;
  expect(b.attendance.subjectThreshold).toBe(85);
  expect(b.grading.bands[0].points).toBe(10);
 });
 it('shows missing results without a fabricated zero',()=>{
  expect(percent(null)).toBe('—');
  expect(number(undefined)).toBe('—');
  expect(percent(85)).toBe('85.00%');
  expect(number(8.5)).toBe('8.50');
 });
 it('formats a local calendar date',()=>expect(today()).toMatch(/^\d{4}-\d{2}-\d{2}$/));
});
