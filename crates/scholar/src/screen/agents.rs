use super::{*,shell::*,workers::*,layout::line};
use scholar_core::{AgentMessage,Recipient,MeetingRequest,Contract,Device};
use crossterm::event::KeyCode::{self,*};
use ratatui::{Frame,layout::Rect};
use uuid::Uuid;

pub enum Rows {Machines(Vec<Device>),Contracts(Vec<Contract>)}
#[derive(Default)]
pub struct Directory {
    rows:Vec<(String,String)>,
    selected:usize,
    pending:Option<mpsc::Receiver<Result<Rows>>>,
    status:String,
}
impl Shell {
    pub fn load_agents(&mut self){
        let machines=self.view==View::Machines;
        self.agents=Directory::default();
        if self.demo {
            self.agents.rows=if machines {vec![("Laptop".into(),"codex".into())]}else{vec![]};
            return;
        }
        let (tx,rx)=mpsc::sync_channel(1);
        if self.send.as_ref().is_some_and(|s|s.try_send(Work::Directory(machines,tx)).is_ok()){
            self.agents.pending=Some(rx);
            self.agents.status="Loading…".into();
        }else{self.agents.status="Worker busy. Press r to refresh.".into()}
    }
    pub fn read_agents(&mut self)->bool{
        let d=&mut self.agents;
        let Some(result)=d.pending.as_ref().and_then(|rx|rx.try_recv().ok()) else{return false};
        d.pending=None;
        d.status.clear();
        match result {
            Ok(Rows::Machines(devices))=>for device in devices {
                let status=if device.online{"online"}else{"offline"};
                for runtime in device.runtimes {
                    d.rows.push((format!("{} · {status}",device.name),runtime));
                }
            },
            Ok(Rows::Contracts(rows))=>for row in rows{d.rows.push((row.state,row.detail))},
            Err(e)=>d.status=e.to_string(),
        }
        true
    }
    pub fn agent_key(&mut self,k:KeyCode){
        let d=&mut self.agents;
        let machines=self.view==View::Machines;
        let draft=match k {
            Up=>{d.selected=d.selected.saturating_sub(1);return}
            Down=>{d.selected=(d.selected+1).min(d.rows.len().saturating_sub(1));return}
            Char('r')=>{self.load_agents();return}
            Char('m') if !machines=>"/meet ".into(),
            Enter if !machines=>"/peer ".into(),
            Enter=>{
                let Some((name,runtime))=d.rows.get(d.selected) else{return};
                format!("/machine {} | {runtime} | ",name.rsplit_once(" · ").map_or(name.as_str(),|p|p.0))
            }
            _=>return,
        };
        self.tab=self.chats.len();
        self.chats.push(Default::default());
        self.drafts.push(draft);
        self.chats[self.tab].cursor=self.drafts[self.tab].len();
        self.open(View::Home)
    }
}
pub fn draw(f:&mut Frame,a:Rect,s:&Shell){
    let d=&s.agents;
    let machines=s.view==View::Machines;
    line(f,a,0,if machines{" Enter  Message machine    r  Refresh"}else{" Enter  Message paired agent    m  Request meeting    r  Refresh"},s.theme.accent());
    if !machines{
        line(f,a,2," /peer NAME OR EMAIL | MESSAGE",s.theme.base(false));
        line(f,a,3," /meet NAME | MINUTES | YYYY-MM-DD | HH:MM | TITLE",s.theme.base(false));
        line(f,a,5," Contracts · owner sends only",s.theme.accent());
    }
    let first=if machines{2}else{6};
    line(f,a,first,if d.status.is_empty() && d.rows.is_empty(){" No results"}else{&d.status},s.theme.muted());
    let n=(a.height-first) as usize;
    for (i,(name,detail)) in d.rows.iter().enumerate().skip((d.selected+1).saturating_sub(n)).take(n){
        let selected=i==d.selected;
        line(f,a,first+(i-(d.selected+1).saturating_sub(n)) as u16,format!("{} {name}   {detail}",if selected{">"}else{" "}),if selected{s.theme.accent()}else{s.theme.base(false)});
    }
}
pub fn parse(raw:&str,agent:Option<Recipient>,thread_id:Option<Uuid>)->Result<Op>{
    let (recipient,message)=if let Some(agent)=agent{(agent,raw)}else{
        let (cmd,args)=raw.split_once(' ').unwrap_or((raw,""));
        let mut parts=args.split('|').map(str::trim);
        let contact=parts.next().unwrap_or_default();
        if contact.is_empty(){return Err(Error::Action("Enter a machine or saved contact."))}
        match cmd{
            "/meet"=>{
                let mut next=||parts.next().unwrap_or_default();
                let duration_minutes=next().parse().unwrap_or_default();
                let dates=next();
                let time=next();
                let req=MeetingRequest{contact:contact.into(),title:next().into(),duration_minutes,preferred_dates:dates.split(',').map(|v|v.trim().into()).collect(),exact_time:time.contains(':').then(||time.into()),preferred_time_of_day:(!time.contains(':')).then(||time.into()),idempotency_key:Uuid::new_v4()};
                req.validate()?;
                return Ok(Op::Meeting(req))
            }
            "/machine"=>{
                let mut p=args.splitn(3,'|').map(str::trim);
                p.next();
                let runtime=p.next().unwrap_or_default();
                (Recipient::Machine{to:contact.into(),name:contact.into(),runtime:runtime.into()},p.next().unwrap_or_default())
            },
            _=>(Recipient::Peer(contact.into()),args.split_once('|').map_or("",|p|p.1.trim())),
        }
    };
    if message.is_empty() || message.encode_utf16().count()>8000{return Err(Error::Action("Use | followed by a message of 1–8000 characters."))}
    Ok(Op::Message(AgentMessage{recipient,message:message.into(),message_id:Uuid::new_v4(),thread_id}))
}
pub fn follow(t:Turn,demo:bool,tx:mpsc::SyncSender<Update>,ui:thread::Thread){
    let send=|r|{let ok=tx.send((t.tab,t.id,r)).is_ok();ui.unpark();ok};
    let run=||->Result<Outcome>{
        if demo{return Ok(match t.op{Op::Message(_)=>Outcome::Answer(Uuid::new_v4(),"Demo agent answered · Hello!".into()),_=>Outcome::Text("Demo meeting proposed".into(),String::new())})}
        let api=LiveCalendar::new(Session::load(Access::ReadWrite)?)?;
        if t.cancel.load(Ordering::Acquire){return Err(Error::Action("Interrupted"))}
        match &t.op{
            Op::Message(m)=>api.message_agent(m,|status,_|{
                if !send(Ok(Outcome::Progress(status.into()))){return false}
                thread::sleep(Duration::from_secs(2));
                !t.cancel.load(Ordering::Acquire)
            }).map(|(id,text)|Outcome::Answer(id,text)),
            Op::Meeting(m)=>api.request_meeting(m).map(|answer|Outcome::Text(answer,"Meeting request".into())),
            _=>unreachable!()
        }
    };
    send(run());
}