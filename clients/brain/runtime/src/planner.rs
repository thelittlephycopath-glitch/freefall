//! Validated task DAG and deterministic dependency-state tracking.
use std::collections::BTreeSet;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum StepState{Pending,Ready,Running,Completed,Failed,Blocked}
#[derive(Debug,Clone,PartialEq,Eq)]pub struct TaskStep{pub id:u32,pub description:String,pub depends_on:Vec<u32>,pub state:StepState}
#[derive(Debug,Clone,Default,PartialEq,Eq)]pub struct TaskPlan{pub goal:String,pub steps:Vec<TaskStep>}
impl TaskPlan{
 pub fn validate(&self)->Result<(),String>{
  let mut ids=BTreeSet::new();for s in &self.steps{if s.id==0||!ids.insert(s.id){return Err("step IDs must be unique and nonzero".into());}if s.description.trim().is_empty(){return Err(format!("step {} has no description",s.id));}}
  for s in &self.steps{for d in &s.depends_on{if *d==s.id||!ids.contains(d){return Err(format!("step {} has invalid dependency {}",s.id,d));}}}
  let mut done=BTreeSet::new();loop{let before=done.len();for s in &self.steps{if s.depends_on.iter().all(|d|done.contains(d)){done.insert(s.id);}}if done.len()==before{break;}}
  if done.len()!=self.steps.len(){return Err("dependency cycle".into());}Ok(())
 }
 pub fn refresh_ready(&mut self){let done=self.steps.iter().filter(|s|s.state==StepState::Completed).map(|s|s.id).collect::<BTreeSet<_>>();for s in &mut self.steps{if matches!(s.state,StepState::Pending|StepState::Blocked){s.state=if s.depends_on.iter().all(|d|done.contains(d)){StepState::Ready}else{StepState::Blocked};}}}
 pub fn mark_completed(&mut self,id:u32)->Result<(),String>{let s=self.steps.iter_mut().find(|s|s.id==id).ok_or_else(||format!("unknown step {id}"))?;if !matches!(s.state,StepState::Ready|StepState::Running){return Err("step is not ready".into());}s.state=StepState::Completed;self.refresh_ready();Ok(())}
 pub fn ready_steps(&self)->impl Iterator<Item=&TaskStep>{self.steps.iter().filter(|s|s.state==StepState::Ready)}
 pub fn is_complete(&self)->bool{!self.steps.is_empty()&&self.steps.iter().all(|s|s.state==StepState::Completed)}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn dependencies_gate_next_step(){let mut p=TaskPlan{goal:"task".into(),steps:vec![TaskStep{id:1,description:"inspect".into(),depends_on:vec![],state:StepState::Pending},TaskStep{id:2,description:"act".into(),depends_on:vec![1],state:StepState::Pending}]};p.validate().unwrap();p.refresh_ready();assert_eq!(p.ready_steps().map(|s|s.id).collect::<Vec<_>>(),vec![1]);p.mark_completed(1).unwrap();assert_eq!(p.ready_steps().map(|s|s.id).collect::<Vec<_>>(),vec![2]);}
 #[test]fn cycles_are_rejected(){let p=TaskPlan{goal:"bad".into(),steps:vec![TaskStep{id:1,description:"a".into(),depends_on:vec![2],state:StepState::Pending},TaskStep{id:2,description:"b".into(),depends_on:vec![1],state:StepState::Pending}]};assert!(p.validate().is_err());}
}
