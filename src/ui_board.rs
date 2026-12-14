use crate::{Message, board::{Board, N, AREA, Side}};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, Pixels, mouse};
use iced::widget::canvas::{self, Path, Stroke, Frame, Geometry, Action, Event};

pub struct BoardView<'a> { pub board:&'a Board, pub last:Option<usize>, pub win:&'a [usize], pub interactive:bool }
#[derive(Clone,Copy)]
struct Grid { x:f32,y:f32,cell:f32 }
impl Grid {
    fn new(b:Rectangle)->Self {
        let side=(b.width.min(b.height)-44.0).max(1.0);
        Self{x:(b.width-side)/2.0,y:(b.height-side)/2.0,cell:side/N as f32}
    }
    fn origin(self,p:usize)->Point {Point::new(self.x+(p%N) as f32*self.cell,self.y+(p/N) as f32*self.cell)}
    fn center(self,p:usize)->Point {let o=self.origin(p);Point::new(o.x+self.cell/2.0,o.y+self.cell/2.0)}
    fn at(self,p:Point)->Option<usize>{
        let x=(p.x-self.x)/self.cell;let y=(p.y-self.y)/self.cell;
        if x>=0.0 && y>=0.0 && x<N as f32 && y<N as f32{Some(y.floor() as usize*N+x.floor() as usize)}else{None}
    }
}
fn rgb(r:u8,g:u8,b:u8)->Color{Color::from_rgb8(r,g,b)}
fn line(frame:&mut Frame,a:Point,b:Point,color:Color,width:f32){frame.stroke(&Path::line(a,b),Stroke::default().with_color(color).with_width(width));}
fn mark(frame:&mut Frame,center:Point,cell:f32,side:Side,color:Color){
    let r=cell*0.27;let w=(cell*0.09).clamp(1.5,4.0);
    let stroke=Stroke::default().with_color(color).with_width(w).with_line_cap(canvas::LineCap::Round);
    match side {
        Side::X=>{
            frame.stroke(&Path::line(Point::new(center.x-r,center.y-r),Point::new(center.x+r,center.y+r)),stroke.clone());
            frame.stroke(&Path::line(Point::new(center.x-r,center.y+r),Point::new(center.x+r,center.y-r)),stroke);
        },
        Side::O=>frame.stroke(&Path::circle(center,r),stroke),
    }
}
impl canvas::Program<Message> for BoardView<'_> {
    type State=();
    fn update(&self,_state:&mut (),event:&Event,bounds:Rectangle,cursor:mouse::Cursor)->Option<Action<Message>>{
        if !self.interactive{return None;}
        if matches!(event,Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))){
            let p=Grid::new(bounds).at(cursor.position_in(bounds)?)?;
            if self.board.empty(p){return Some(Action::publish(Message::Play(p)).and_capture());}
        }
        None
    }
    fn mouse_interaction(&self,_state:&(),bounds:Rectangle,cursor:mouse::Cursor)->mouse::Interaction{
        if self.interactive && cursor.position_in(bounds).and_then(|p|Grid::new(bounds).at(p)).is_some_and(|p|self.board.empty(p)) {mouse::Interaction::Pointer}else{mouse::Interaction::default()}
    }
    fn draw(&self,_state:&(),renderer:&Renderer,_theme:&Theme,bounds:Rectangle,cursor:mouse::Cursor)->Vec<Geometry>{
        let mut f=Frame::new(renderer,bounds.size());let g=Grid::new(bounds);let span=g.cell*N as f32;
        let origin=Point::new(g.x,g.y);
        f.fill_rectangle(origin,Size::new(span,span),rgb(23,35,52));
        for p in 0..AREA {
            let color=if self.win.contains(&p){Some(rgb(26,92,78))}else if Some(p)==self.last{Some(rgb(52,69,91))}else{None};
            if let Some(c)=color{f.fill_rectangle(g.origin(p),Size::new(g.cell,g.cell),c);}
        }
        if self.interactive {
            if let Some(p)=cursor.position_in(bounds).and_then(|p|g.at(p)).filter(|&p|self.board.empty(p)){
                f.fill_rectangle(g.origin(p),Size::new(g.cell,g.cell),rgb(42,65,83));
            }
        }
        for i in 0..=N {
            let d=i as f32*g.cell;let c=if i==0||i==N{rgb(99,121,147)}else{rgb(55,72,94)};
            line(&mut f,Point::new(g.x+d,g.y),Point::new(g.x+d,g.y+span),c,1.0);
            line(&mut f,Point::new(g.x,g.y+d),Point::new(g.x+span,g.y+d),c,1.0);
        }
        for i in 0..N {
            let label=format!("{:02}",i+1);let c=rgb(169,187,209);
            f.fill_text(canvas::Text{content:label.clone(),position:Point::new(g.x+(i as f32+0.5)*g.cell-7.0,g.y-20.0),color:c,size:Pixels(12.0),..Default::default()});
            f.fill_text(canvas::Text{content:label,position:Point::new(g.x-19.0,g.y+(i as f32+0.5)*g.cell-7.0),color:c,size:Pixels(12.0),..Default::default()});
        }
        for p in 0..AREA {
            if let Some(side)=self.board.at(p){
                let c=if self.win.contains(&p){rgb(124,255,210)}else if side==Side::X{rgb(101,193,255)}else{rgb(255,178,108)};
                mark(&mut f,g.center(p),g.cell,side,c);
                if Some(p)==self.last {
                    let o=g.origin(p);f.fill(&Path::circle(Point::new(o.x+g.cell*0.84,o.y+g.cell*0.16),2.4),rgb(255,239,172));
                }
            }
        }
        if let (Some(&a),Some(&b))=(self.win.first(),self.win.last()){
            line(&mut f,g.center(a),g.center(b),rgb(89,219,166),2.5);
        }
        vec![f.into_geometry()]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn grid_center_and_boundary(){let g=Grid::new(Rectangle{x:0.0,y:0.0,width:600.0,height:560.0});for p in 0..AREA{assert_eq!(g.at(g.center(p)),Some(p));}assert_eq!(g.at(Point::new(g.x-1.0,g.y)),None);assert_eq!(g.at(Point::new(g.x+g.cell*N as f32+1.0,g.y)),None);}
}
