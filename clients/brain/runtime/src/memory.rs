//! Local linked notebook and deterministic inverted-index retrieval.
use std::collections::{BTreeMap,BTreeSet};
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Note{pub id:u64,pub title:String,pub body:String,pub tags:Vec<String>,pub links:Vec<u64>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SearchHit{pub note_id:u64,pub score:u32}
#[derive(Debug,Default,Clone)]
pub struct Notebook{notes:BTreeMap<u64,Note>,index:BTreeMap<String,BTreeSet<u64>>}
fn terms(s:&str)->impl Iterator<Item=String>+'_ {s.split(|c:char|!c.is_alphanumeric()).filter(|x|!x.is_empty()).map(str::to_lowercase)}
impl Notebook{
 pub fn insert(&mut self,n:Note)->Result<(),String>{
  if n.id==0{return Err("note id zero is reserved".into());}
  if n.links.contains(&n.id){return Err("self-link is invalid".into());}
  if self.notes.contains_key(&n.id){return Err(format!("duplicate note id {}",n.id));}
  let mut words=BTreeSet::new();words.extend(terms(&n.title));words.extend(terms(&n.body));for t in &n.tags{words.extend(terms(t));}
  for w in words{self.index.entry(w).or_default().insert(n.id);}self.notes.insert(n.id,n);Ok(())
 }
 pub fn get(&self,id:u64)->Option<&Note>{self.notes.get(&id)}
 pub fn len(&self)->usize{self.notes.len()}
 pub fn is_empty(&self)->bool{self.notes.is_empty()}
 pub fn search(&self,q:&str,limit:usize)->Vec<SearchHit>{
  let mut scores=BTreeMap::<u64,u32>::new();for term in terms(q){if let Some(ids)=self.index.get(&term){for id in ids{*scores.entry(*id).or_default()+=1;}}}
  let mut hits=scores.into_iter().map(|(note_id,score)|SearchHit{note_id,score}).collect::<Vec<_>>();
  hits.sort_by(|a,b|b.score.cmp(&a.score).then_with(||a.note_id.cmp(&b.note_id)));hits.truncate(limit);hits
 }
 pub fn related(&self,start:u64,max_depth:usize,limit:usize)->Vec<u64>{
  let mut seen=BTreeSet::new();let mut stack=vec![(start,0usize)];
  while let Some((id,d))=stack.pop(){if d>max_depth||seen.contains(&id)||seen.len()>=limit+1{continue;}seen.insert(id);if let Some(n)=self.notes.get(&id){for x in n.links.iter().rev(){stack.push((*x,d+1));}}}
  seen.remove(&start);seen.into_iter().take(limit).collect()
 }
}
#[cfg(test)]mod tests{
 use super::*;fn n(id:u64,title:&str,body:&str,links:Vec<u64>)->Note{Note{id,title:title.into(),body:body.into(),tags:vec![],links}}
 #[test]fn search_finds_aot_without_model(){let mut b=Notebook::default();b.insert(n(1,"AOT compilation","Android runtime concepts",vec![2])).unwrap();b.insert(n(2,"Android runtime","ART execution model",vec![])).unwrap();assert_eq!(b.search("Android AOT",5)[0].note_id,1);}
 #[test]fn graph_walk_is_bounded(){let mut b=Notebook::default();b.insert(n(1,"one","",vec![2])).unwrap();b.insert(n(2,"two","",vec![3])).unwrap();b.insert(n(3,"three","",vec![1])).unwrap();assert_eq!(b.related(1,4,10).len(),2);}
}
