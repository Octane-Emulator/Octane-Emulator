//! What can be asked of the wired in a room.

use std::collections::BTreeSet;
use std::sync::Arc;

use jiff::tz::TimeZone;

use crate::floor::{Direction, Position};
use crate::furniture::chest::Refusal;
use crate::furniture::window::{Order, Window};
use crate::furniture::wired::contract::{Draft, Outcome};
use crate::furniture::wired::{Family, Form, Neighbour, Offer, OwnGuild, Raffle, WebKey};
use crate::furniture::{Item, ItemId};
use crate::room::syllabus::{Headway, Syllabus};
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::contracts::DEALING;
use crate::room::wired::event::Who;
use crate::room::wired::{
    BoardWish, Construction, Delivery, Exit, Face, LinkWish, Loan, MenuOf, MonitorWish, PrizeCall,
    SharedNews, Supplies, Telling, ToolWish, WebCall,
};
use crate::room::{Command, Room};

/// Something for the wired in a room to do.
#[derive(Debug)]
pub enum WiredCommand {
    /// What somebody said was a command, which has been carried out. Nobody sees the line, but wired hears it.
    HearCommand(VisitId, String),
    /// Somebody wants to know what a box is set to.
    OpenBox(VisitId, ItemId),
    /// Somebody sets a box, with a form for one of some family, or one that could not be made out.
    SetBox(VisitId, ItemId, Family, Option<Box<Form>>),
    /// The other rooms of the owner offer this, which somebody has to know who opens a box or has sent in a form for it.
    Consult(
        VisitId,
        ItemId,
        Option<(Family, Box<Form>)>,
        Arc<[Neighbour]>,
    ),
    /// Whoever has a box has these groups, which somebody has to know who opens it or has sent in a form for it.
    ConsultGuilds(
        VisitId,
        ItemId,
        Option<(Family, Box<Form>)>,
        Arc<[OwnGuild]>,
    ),
    /// Somebody is this far with quests and the tasks of the day, and whether the hotel says so because it has done something
    /// the room has asked for.
    Headway(VisitId, Box<Headway>, bool),
    /// This is what the others have that the room goes by, and nothing else.
    Borrow(Box<Loan>),
    /// One of them offers something else from now on.
    NoteOffer(Arc<Offer>),
    /// Something has become of a variable that several rooms go by, and whether it is this room that has said so.
    HearOf(SharedNews, bool),
    /// Somebody's client wants to know whether the list of variables it has is still right.
    SumUpVariables(VisitId),
    /// Somebody's client has this list of variables, each by its name and its number, and wants to know what
    /// is not right about it.
    CompareVariables(VisitId, Vec<(String, i32)>),
    /// Somebody wants something with a Link. The [`Ledger`](crate::Ledger) says whether it is theirs.
    WishForLink(VisitId, ItemId, LinkWish),
    /// Of all Links of a user that are here, only these are heard by anything from now on.
    ConnectLinks(i32, Vec<ItemId>),
    /// Something comes out of a Link.
    Deliver(Box<Delivery>),
    /// Somebody's client opens its own window for a contract, and asks what is in there.
    ShowContract(VisitId, ItemId),
    /// Somebody changes a contract in that window.
    SetContract(VisitId, Box<Draft>),
    /// Something has come of a contract, or of what a box gives, or nothing has. This is whom triggers are to hear of it about,
    /// if anybody.
    Conclude(Option<Who>, ItemId, Outcome),
    /// Nothing has come of a deal by a contract, whether or not triggers are to hear of it. The monitor says so of this contract or
    /// effect.
    NoteNoDeal(Refusal, ItemId),
    /// Somebody who builds with wired wants something with the variables of the room, or with what has them.
    Tool(VisitId, ToolWish),
    /// Somebody's client wants something with the boards beside variables.
    Board(VisitId, BoardWish),
    /// A program wants something of the room over the web.
    Browse(WebCall),
    /// Somebody wants another key for programs in a box, the one for reading or the other. This is it, if they may.
    ChangeKey(VisitId, ItemId, bool, WebKey),
    /// This is who some users are that the room has asked for. One that is nobody has no name.
    HearFaces(Vec<Face>),
    /// This is what the room has [asked for](crate::room::Provision::Make), for this square, facing this way.
    PutOut(Vec<Item>, Position, Direction),
    /// Somebody may go whom the room has [wanted to go](crate::room::Provision::SendOff).
    SendOff(VisitId, Exit),
    /// Somebody who builds with wired wants to see how it gets on.
    Watch(VisitId, MonitorWish),
    /// Somebody has the furniture of a box put back as it was when that was set.
    ApplySnapshot(VisitId, ItemId),
    /// Somebody wants the boxes of the room drawn up. The [`Ledger`](crate::Ledger) says what comes of it.
    DrawUp(VisitId),
    /// Somebody wants a blueprint built.
    Plan(VisitId, Box<Construction>),
    /// This is what it takes.
    Build(VisitId, Box<Construction>, Box<Supplies>),
    /// Everything is to be as it was when the room opened. It has to be closed after this and opened again.
    RollBack,
    /// Boxes go by these clocks from now on.
    KeepTime(TimeZone),
    /// These are the achievements wired may get people further with from now on, and the quests and the tasks of the day there
    /// are.
    Learn(Arc<BTreeSet<String>>, Arc<Syllabus>),
    /// Somebody has won something out of a box, which was set to this.
    CountPrize(ItemId, Box<Raffle>),
    /// The hotel wants to know what there is to win in a box.
    TellOfPrizes(PrizeCall),
    /// Somebody has pressed a key, by the client's number.
    PressKey(VisitId, i32),
    /// Somebody has clicked whoever goes by this number in the room, and their client tells of it in one of two ways.
    Tap(VisitId, i32, Telling),
    /// Somebody has chosen a button in one of the menus that boxes make.
    Choose(VisitId, MenuOf, ItemId),
    /// Somebody has come to be in the group of this number, or, if this is so, is not in it any more.
    ChangeGroup(VisitId, i32, bool),
    /// Somebody wants to know what is in the window of a piece, to set it.
    AskWindow(VisitId, ItemId),
    /// Somebody sets one: as they have sent it, and without the words that nobody may be shown. The latter is missing if nobody
    /// has looked for them, and then it is not set.
    SetWindow(VisitId, Box<Order>, Option<Box<Window>>),
    /// Somebody has done something in one that is open for them: the number their client gives that, what it is, and what
    /// goes with it.
    AnswerWindow(VisitId, ItemId, i32, String, String),
    /// Somebody has shut one.
    ShutWindow(VisitId, ItemId),
    /// Somebody writes this on a label.
    WriteLabel(VisitId, ItemId, String),
    /// Somebody gives one this colour, and has these people read it, by the client's numbers, be it open all the time or not.
    SetLabel(VisitId, ItemId, (i32, i32), bool),
    /// Something that was said on somebody's view in the room of this number is over: which bubble it was, and how it ended, by
    /// the client's numbers.
    ConcludeSpeech(VisitId, i32, (i32, i32)),
    /// Somebody wants to have their view back that wired shows around.
    SkipScene(VisitId),
    /// The boxes of the room ask people into a group more often than the hotel lets them.
    WarnOfInvitations,
}

impl<C> From<WiredCommand> for Command<C> {
    fn from(command: WiredCommand) -> Self {
        Self::Wired(command)
    }
}

impl<C: Client> Room<C> {
    /// Does what is asked of the wired in the room.
    pub(in crate::room) fn see_to_wired(&mut self, command: WiredCommand) {
        match command {
            WiredCommand::CountPrize(id, raffle) => self.count_prize(id, &raffle),
            WiredCommand::TellOfPrizes(call) => self.tell_of_prizes(call),
            WiredCommand::Tool(visit, wish) => self.see_to_tools(visit, wish),
            WiredCommand::Board(visit, wish) => self.see_to_boards(visit, wish),
            WiredCommand::Browse(call) => self.browse(call),
            WiredCommand::ChangeKey(visit, id, reads, key) => {
                self.change_key(visit, id, reads, key);
            }
            WiredCommand::HearFaces(faces) => self.hear_faces(faces),
            WiredCommand::PressKey(visit, key) => self.press_key(visit, key),
            WiredCommand::Tap(visit, unit, told) => self.tap(visit, unit, told),
            WiredCommand::Choose(visit, of, button) => self.choose(visit, of, button),
            WiredCommand::ChangeGroup(visit, group, has_left) => {
                self.change_group(visit, group, has_left);
            }
            WiredCommand::AskWindow(visit, id) => self.show_window_form(visit, id),
            WiredCommand::SetWindow(visit, order, clean) => {
                self.set_window(visit, &order, clean.map(|clean| *clean));
            }
            WiredCommand::AnswerWindow(visit, id, request, name, value) => {
                self.answer_window(visit, id, (request, &name, &value));
            }
            WiredCommand::ShutWindow(visit, id) => self.shut_window(visit, id),
            WiredCommand::WriteLabel(visit, id, text) => self.write_label(visit, id, &text),
            WiredCommand::SetLabel(visit, id, looks, stays_open) => {
                self.set_label(visit, id, looks, stays_open);
            }
            WiredCommand::ConcludeSpeech(visit, room, speech) => {
                self.conclude_speech(visit, room, speech);
            }
            WiredCommand::SkipScene(visit) => self.skip_scene(visit),
            WiredCommand::WarnOfInvitations => self.warn_of_invitations(),
            WiredCommand::PutOut(items, square, facing) => {
                self.put_out_made(items, square, facing);
            }
            WiredCommand::SendOff(visit, exit) => self.begin_to_go(visit, exit),
            WiredCommand::Watch(visit, wish) => self.show_monitor(visit, &wish),
            WiredCommand::ApplySnapshot(visit, id) => self.apply_snapshot(visit, id),
            WiredCommand::DrawUp(visit) => self.draw_up(visit),
            WiredCommand::Plan(visit, construction) => self.plan_copy(visit, construction),
            WiredCommand::Build(visit, construction, supplies) => {
                self.build_copy(visit, construction, *supplies);
            }
            WiredCommand::RollBack => self.roll_back(),
            WiredCommand::KeepTime(zone) => self.settings.wired.zone = zone,
            WiredCommand::Learn(achievements, syllabus) => self.learn(achievements, syllabus),
            WiredCommand::HearCommand(visit, text) => self.say_to_wired(visit, &text),
            WiredCommand::OpenBox(visit, item) => self.open_box(visit, item),
            WiredCommand::SetBox(visit, item, family, form) => {
                self.set_box(visit, item, family, form);
            }
            WiredCommand::Consult(visit, item, form, neighbours) => {
                self.consult(visit, item, form, &neighbours);
            }
            WiredCommand::ConsultGuilds(visit, item, form, guilds) => {
                self.consult_guilds(visit, item, form, &guilds);
            }
            WiredCommand::Headway(visit, headway, is_answer) => {
                self.note_headway(visit, *headway, is_answer);
            }
            WiredCommand::Borrow(loan) => self.borrow(*loan),
            WiredCommand::NoteOffer(offer) => self.note_offer(offer),
            WiredCommand::HearOf(news, is_own) => self.hear_of(news, is_own),
            WiredCommand::SumUpVariables(visit) => self.sum_up_variables(visit),
            WiredCommand::CompareVariables(visit, known) => self.compare_variables(visit, &known),
            WiredCommand::WishForLink(visit, link, wish) => self.wish_for_link(visit, link, wish),
            WiredCommand::ConnectLinks(owner, links) => self.connect_links(owner, links),
            WiredCommand::Deliver(delivery) => self.receive(&delivery),
            WiredCommand::ShowContract(visit, contract) => self.show_contract(visit, contract),
            WiredCommand::SetContract(visit, draft) => self.set_contract(visit, &draft),
            WiredCommand::Conclude(who, item, outcome) => self.conclude(who, item, outcome),
            WiredCommand::NoteNoDeal(why, item) => self.note_no_deal(why, DEALING, item),
        }
    }
}
