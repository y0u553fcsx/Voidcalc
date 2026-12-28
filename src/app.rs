//! Everything behind the window: pages, panels and what each click or key does.

use crate::art::{Rect, Theme, Type, ACCENTS};
use crate::lang::{self, LANGS};
use crate::settings::{self, TABS};
use crate::setup::{Do, Setup};
use crate::themes::THEMES;
use crate::calc::*;
use crate::convert::{self, Rates, CATEGORIES, TEMPERATURE};
use crate::date::{self, Date};
use crate::display::Hits;
use crate::expr::{Node, K, T};
use crate::graph::{Graph, FUNCTIONS};
use crate::input;
use crate::update::{self, Update};
use crate::num::{Angle, Cx, Digits, Er, Num, Rat};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Standard,
    Scientific,
    Graphing,
    Programmer,
    Date,
    Complex,
    Equation,
    Matrix,
    Vector,
    Stats,
    Table,
    Convert(usize),
    Settings,
}

/// Title and icon of the calculator pages, in menu order.
pub const PAGES: [(Page, &str, &str); 11] = [
    (Page::Standard, "Standard", "standard"),
    (Page::Scientific, "Scientific", "scientific"),
    (Page::Graphing, "Graphing", "graph"),
    (Page::Programmer, "Programmer", "programmer"),
    (Page::Date, "Date calculation", "date"),
    (Page::Complex, "Complex numbers", "complex"),
    (Page::Equation, "Equations", "equation"),
    (Page::Matrix, "Matrices", "matrix"),
    (Page::Vector, "Vectors", "vector"),
    (Page::Stats, "Statistics", "stats"),
    (Page::Table, "Function table", "table"),
];

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Convert(i) => CATEGORIES[i].name,
            Page::Settings => "Settings",
            p => PAGES.iter().find(|x| x.0 == p).map_or("", |x| x.1),
        }
    }
    /// The calculator mode a page works in.
    pub fn mode(self) -> Option<Mode> {
        Some(match self {
            Page::Standard | Page::Scientific | Page::Graphing => Mode::Comp,
            Page::Programmer => Mode::Base,
            Page::Complex => Mode::Cmplx,
            Page::Equation => Mode::Eqn,
            Page::Matrix => Mode::Matrix,
            Page::Vector => Mode::Vector,
            Page::Stats => Mode::Stat,
            Page::Table => Mode::Table,
            Page::Date | Page::Convert(_) | Page::Settings => return None,
        })
    }
    /// Pages with the scientific keypad.
    pub fn keypad(self) -> bool {
        self.has_side() && !matches!(self, Page::Standard | Page::Programmer)
    }
    /// Pages with a history and memory.
    pub fn has_side(self) -> bool {
        self.mode().is_some() && self != Page::Graphing
    }
    fn code(self) -> usize {
        match self {
            Page::Convert(i) => 100 + i,
            Page::Settings => 1,
            p => PAGES.iter().position(|x| x.0 == p).unwrap_or(1),
        }
    }
    fn from_code(n: usize) -> Page {
        match n.checked_sub(100) {
            Some(i) if i < CATEGORIES.len() => Page::Convert(i),
            _ => PAGES.get(n).map_or(Page::Scientific, |p| p.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Popup {
    Trig,
    Function,
    Variables,
    Constants,
    Conversions,
    /// Unit list for the first or second value.
    Unit(usize),
    /// Calendar for the first or second date.
    Calendar(usize),
}

/// A choice on the settings page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opt {
    /// 0 follows the system.
    Lang,
    Look,
    Theme,
    Accent,
    Angle,
    Format,
    Places,
    Mark,
    Textbook,
    Mixed,
    Polar,
    Freq,
    Pin,
    Updates,
    Clear,
}

/// What a click on some spot does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    None,
    /// Beside an open panel: close it.
    Away,
    Key(Key),
    /// A key of the scientific keypad, which listens to SHIFT and ALPHA.
    Face(Key),
    /// Constant or conversion by number.
    Code(u8),
    T(T),
    B(K),
    /// Entry of an on-screen menu.
    Item(u8),
    /// Cell of a data table.
    Cell(usize, usize),
    Go(Page),
    Drawer,
    /// History (`false`) or memory (`true`) panel.
    Side(bool),
    Open(Popup),
    Negate,
    ClearEntry,
    Root,
    CycleAngle,
    Menu(Menu),
    Eqn(u8),
    Radix(u32),
    MemClear,
    MemRecall(usize),
    MemAdd(usize, bool),
    MemStore,
    MemDelete(usize),
    Entry(usize),
    ClearHistory,
    /// Select a plotted function.
    Function(usize),
    /// In, out or home.
    Zoom(i8),
    Plot,
    Unit(usize),
    Value(usize),
    Digit(char),
    Swap,
    Refresh,
    CheckUpdate,
    GetUpdate,
    DateMode(bool),
    Day(i64),
    Months(i32),
    Subtract(bool),
    Field(usize),
    Step(usize, i32),
    Set(Opt, u8),
    /// A section of the settings.
    Tab(usize),
    /// Leave the settings.
    Back,
    /// The empty part of the title bar.
    Caption,
    Min,
    Max,
    Close,
    /// In the setup window.
    Setup(Do),
}

/// Keys without a character.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Enter,
    Back,
    Escape,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Tab,
    Home,
    End,
    F(u8),
}

/// Work for the window.
#[derive(Clone, PartialEq, Debug)]
pub enum Effect {
    Fetch,
    Pin(bool),
    /// Ask for the latest version.
    Check,
    /// Open the download page in the browser.
    OpenDownload,
    /// Download the setup file of this version and run it.
    Install(String),
    Setup(Do),
    Look,
    Min,
    Max,
    Close,
}

/// A scroll position and its limit, updated while painting.
#[derive(Clone, Copy, Default, Debug)]
pub struct Scroll {
    pub at: f32,
    pub max: f32,
}

impl Scroll {
    fn by(&mut self, d: f32) {
        self.at = (self.at - d).clamp(0.0, self.max);
    }
}

pub struct Converter {
    /// Selected units per category.
    pub units: [[usize; 2]; CATEGORIES.len()],
    pub money: [String; 2],
    pub text: String,
    /// The value being typed.
    pub side: usize,
    /// The next digit starts a new number.
    pub fresh: bool,
}

impl Converter {
    fn new() -> Converter {
        let mut units = [[0; 2]; CATEGORIES.len()];
        for (u, c) in units.iter_mut().zip(&CATEGORIES) {
            *u = [c.start.0, c.start.1];
        }
        Converter { units, money: ["USD".into(), "EUR".into()], text: "1".into(), side: 0, fresh: true }
    }
}

pub struct Dates {
    pub add: bool,
    pub from: [Date; 2],
    /// Month shown in the calendar.
    pub view: Date,
    pub subtract: bool,
    pub count: [i32; 3],
    pub field: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fetch {
    Idle,
    Busy,
    Failed,
}

pub struct App {
    pub calc: Calc,
    pub page: Page,
    /// The page `calc` was last set up for.
    calc_page: Page,
    pub graph: Graph,
    pub conv: Converter,
    pub dates: Dates,
    pub rates: Rates,
    pub fetch: Fetch,
    pub drawer: bool,
    /// The history panel is open; `side_memory` picks its tab.
    pub side: bool,
    pub side_memory: bool,
    pub popup: Option<Popup>,
    /// Which unit or date the open list is for.
    choosing: usize,
    /// Newest first; the first is the calculator's variable M.
    pub memory: Vec<Cx>,
    /// 0 follows the system, 1 is dark, 2 is light.
    pub look: u8,
    pub accent: usize,
    /// Index into `THEMES`.
    pub theme: usize,
    /// 0 follows the system, others are one more than the index into `LANGS`.
    pub lang: u8,
    /// The section of the settings on screen, and what is typed into their search.
    pub tab: usize,
    pub search: String,
    /// The page the settings go back to.
    before: Page,
    /// The settings show their search.
    pub(crate) nav: bool,
    pub system_lang: usize,
    pub maximized: bool,
    /// This is the installed copy, which can update itself.
    pub can_install: bool,
    /// Set when this is the setup window instead of the calculator.
    pub setup: Option<Setup>,
    pub system_dark: bool,
    pub pinned: bool,
    /// "Clear everything" was clicked once.
    pub sure: bool,
    pub hover: Act,
    pub down: Act,
    /// Drawer, side panel, popup, settings.
    pub scroll: [Scroll; 4],
    pub update: Update,
    /// Look for a new version once a day.
    pub auto_update: bool,
    /// Unix time of the last successful check.
    checked: u64,
    pub effects: Vec<Effect>,
    pub t: Option<Type>,
    pub(crate) hits: Hits,
    pub(crate) k: f32,
    pub(crate) plot: Rect,
}

impl Default for App {
    fn default() -> Self {
        App::new()
    }
}

impl App {
    pub fn new() -> App {
        let today = Date::today();
        App {
            calc: Calc::new(),
            page: Page::Scientific,
            calc_page: Page::Scientific,
            graph: Graph::default(),
            conv: Converter::new(),
            dates: Dates {
                add: false,
                from: [today; 2],
                view: today,
                subtract: false,
                count: [0; 3],
                field: 2,
            },
            rates: Rates::default(),
            fetch: Fetch::Idle,
            drawer: false,
            side: false,
            side_memory: false,
            popup: None,
            choosing: 0,
            memory: vec![],
            look: 0,
            accent: 0,
            theme: 0,
            lang: 0,
            tab: 0,
            search: String::new(),
            before: Page::Scientific,
            nav: false,
            system_lang: 0,
            maximized: false,
            can_install: false,
            setup: None,
            system_dark: true,
            pinned: false,
            sure: false,
            hover: Act::None,
            down: Act::None,
            scroll: Default::default(),
            update: Update::Unknown,
            auto_update: true,
            checked: 0,
            effects: vec![],
            t: Some(Type::new()),
            hits: vec![],
            k: 1.0,
            plot: Rect::default(),
        }
    }

    pub fn language(&self) -> usize {
        match self.lang {
            0 => self.system_lang,
            n => n as usize - 1,
        }
    }
    pub fn colours(&self) -> Theme {
        let dark = match self.look {
            1 => true,
            2 => false,
            _ => self.system_dark,
        };
        Theme::new(self.theme, dark, self.accent)
    }

    /// What is under a point, in pixels, as last painted.
    pub fn hit(&self, x: f32, y: f32) -> Act {
        let (x, y) = (x / self.k, y / self.k);
        self.hits.iter().rev().find(|h| h.0.has(x, y)).map_or(Act::None, |h| h.1)
    }
    /// Every clickable spot of the last paint, in pixels.
    pub fn spots(&self) -> Vec<(f32, f32, Act)> {
        self.hits
            .iter()
            .map(|(r, a)| (r.mid().0 * self.k, r.mid().1 * self.k, *a))
            .collect()
    }
    /// Whether a text cursor is blinking somewhere.
    pub fn editing(&self) -> bool {
        self.setup.is_none() && (self.page == Page::Graphing || self.page.mode().is_some() && self.calc.editing())
    }

    // --------------------------------------------------------------- pages

    pub fn go(&mut self, p: Page) {
        self.drawer = false;
        self.popup = None;
        self.side = false;
        self.sure = false;
        self.scroll[3] = Scroll::default();
        self.search.clear();
        if p == Page::Settings && self.page != p {
            self.before = self.page;
        }
        self.page = p;
        if let Page::Convert(i) = p {
            if CATEGORIES[i].units.is_empty() && self.stale() {
                self.refresh();
            }
            return;
        }
        let Some(mode) = p.mode() else { return };
        let plain = |p| matches!(p, Page::Standard | Page::Scientific);
        self.calc.simple = p == Page::Standard;
        if p != self.calc_page {
            if plain(p) && plain(self.calc_page) {
                // Going between simple and scientific keeps the calculation.
                // A menu over a prompt takes two steps to leave.
                for _ in 0..2 {
                    if !matches!(self.calc.screen, Screen::Edit | Screen::Result(_)) {
                        self.calc.cancel();
                    }
                }
            } else {
                self.calc.set_mode(mode);
            }
            self.calc_page = p;
        }
        if p == Page::Graphing {
            self.select(self.graph.active);
        }
    }
    fn stale(&self) -> bool {
        now().saturating_sub(self.rates.time) > 26 * 3600
    }
    fn refresh(&mut self) {
        if self.fetch != Fetch::Busy {
            self.fetch = Fetch::Busy;
            self.effects.push(Effect::Fetch);
        }
    }
    /// Call once when the program starts, after `load`.
    pub fn start(&mut self) {
        // A clock set back must not stop the checks.
        let due = now().abs_diff(self.checked) >= update::INTERVAL;
        if self.auto_update && due {
            self.check_update();
        }
    }
    /// A check or an update is on its way.
    pub fn updating(&self) -> bool {
        matches!(self.update, Update::Checking | Update::Downloading(_) | Update::Installing)
    }
    fn check_update(&mut self) {
        if !self.updating() {
            self.update = Update::Checking;
            self.effects.push(Effect::Check);
        }
    }
    /// The latest released version, or `None` when it could not be found out.
    pub fn checked(&mut self, latest: Option<String>) {
        self.update = match latest {
            None => Update::Failed,
            Some(v) => {
                self.checked = now();
                match update::newer(&v, update::VERSION) {
                    true => Update::Ready(v),
                    false => Update::Current,
                }
            }
        };
    }
    pub fn fetched(&mut self, r: Option<Rates>) {
        self.fetch = if r.is_some() { Fetch::Idle } else { Fetch::Failed };
        if let Some(r) = r {
            self.set_rates(r);
        }
    }
    pub fn set_rates(&mut self, r: Rates) {
        self.rates = r;
        for m in &mut self.conv.money {
            if !self.rates.per_usd.contains_key(m) {
                *m = "USD".into();
            }
        }
    }
    /// Edit another plotted function.
    fn select(&mut self, i: usize) {
        self.graph.active = i;
        let row = self.graph.rows[i].clone();
        self.calc.screen = Screen::Edit;
        self.calc.ed = crate::editor::Editor::from_row(row, true);
    }

    // -------------------------------------------------------------- clicks

    pub fn click(&mut self, a: Act) {
        let keep = matches!(a, Act::Open(_) | Act::Months(_) | Act::None);
        if !keep {
            self.popup = None;
        }
        if a != Act::Set(Opt::Clear, 0) {
            self.sure = false;
        }
        self.down = a;
        self.act(a);
        self.after();
    }

    fn act(&mut self, a: Act) {
        use Act::*;
        match a {
            None | Plot => {}
            Away => (self.drawer, self.side) = (false, false),
            Key(k) => self.press(k),
            Face(k) => self.face(k),
            Code(n) => {
                use crate::calc::Key::{Del, N};
                [Del, N(n / 10), N(n % 10)].into_iter().for_each(|k| self.calc.press(k));
            }
            T(t) => {
                self.resume();
                self.leave_template(t);
                if t == crate::expr::T::Sub && self.calc.mode != Mode::Base {
                    self.calc.type_minus();
                } else {
                    self.calc.enter(t);
                }
            }
            B(k) => {
                self.resume();
                self.calc.enter_block(k);
            }
            Item(i) => self.calc.press(crate::calc::Key::N(i)),
            Cell(r, c) => self.pick_cell(r, c),
            Go(p) => self.go(p),
            Drawer => {
                self.drawer = !self.drawer;
                self.scroll[0].at = 0.0;
            }
            Side(m) => {
                self.side = !(self.side && self.side_memory == m);
                self.side_memory = m;
                self.scroll[1].at = 0.0;
            }
            Open(p) => {
                self.scroll[2] = Scroll::default();
                match p {
                    Popup::Calendar(i) => {
                        self.choosing = i;
                        self.dates.view = self.dates.from[i];
                    }
                    Popup::Unit(i) => self.choosing = i,
                    _ => {}
                }
                self.popup = if self.popup == Some(p) { Option::None } else { Some(p) };
            }
            Negate => {
                self.resume();
                self.calc.negate();
            }
            ClearEntry => self.calc.clear_entry(),
            Root => {
                self.resume();
                self.calc.root_of_entry();
            }
            CycleAngle => {
                self.calc.setup.angle = match self.calc.setup.angle {
                    Angle::Deg => Angle::Rad,
                    Angle::Rad => Angle::Gra,
                    Angle::Gra => Angle::Deg,
                }
            }
            Menu(m) => self.calc.open_menu(m),
            Eqn(k) => self.calc.open_eqn(k),
            Radix(r) => self.calc.set_radix(r),
            MemClear => {
                self.memory.clear();
                self.calc.env.set_var('M', Num::int(0).into());
            }
            MemRecall(i) => self.recall(i),
            MemAdd(0, minus) => {
                self.calc.shift = minus;
                self.calc.alpha = false;
                self.calc.press(crate::calc::Key::MPlus);
            }
            MemAdd(i, minus) => {
                if let (Some(v), Some(m)) = (self.calc.current(), self.memory.get_mut(i)) {
                    if let Ok(r) = if minus { m.sub(&v) } else { m.add(&v) } {
                        *m = r;
                    }
                }
            }
            MemStore => {
                if self.can_store() {
                    self.calc.store_in('M');
                    if !matches!(self.calc.screen, Screen::Error(..)) {
                        self.memory.insert(0, self.calc.env.var('M').clone());
                        self.memory.truncate(50);
                    }
                }
            }
            MemDelete(i) => {
                if i < self.memory.len() {
                    self.memory.remove(i);
                    let m = self.memory.first().cloned().unwrap_or_else(|| Num::int(0).into());
                    self.calc.env.set_var('M', m);
                }
            }
            Entry(i) => {
                self.calc.show_history(i);
                self.side = false;
                let page = PAGES
                    .iter()
                    .map(|p| p.0)
                    .find(|p| p.mode() == Some(self.calc.mode) && *p != Page::Standard);
                let simple = self.page == Page::Standard && self.calc.mode == Mode::Comp;
                if let Some(p) = page.filter(|_| !simple) {
                    (self.page, self.calc_page) = (p, p);
                    self.calc.simple = false;
                }
            }
            ClearHistory => {
                self.calc.history.clear();
                self.calc.hist_pos = Option::None;
            }
            Function(i) => self.select(i),
            Zoom(0) => self.graph.home(),
            Zoom(n) => self.graph.zoom(if n > 0 { 0.7 } else { 1.0 / 0.7 }, 0.0, 0.0),
            Unit(i) => self.pick_unit(i),
            Value(i) => {
                if self.conv.side != i {
                    self.conv.side = i;
                    self.conv.text = "0".into();
                    self.conv.fresh = true;
                }
            }
            Digit(c) => self.digit(c),
            Swap => {
                if let Page::Convert(i) = self.page {
                    self.conv.units[i].swap(0, 1);
                    if CATEGORIES[i].units.is_empty() {
                        self.conv.money.swap(0, 1);
                    }
                }
            }
            Refresh => self.refresh(),
            CheckUpdate => self.check_update(),
            GetUpdate => match &self.update {
                Update::Ready(v) | Update::DownloadFailed(v) if self.can_install => {
                    self.effects.push(Effect::Install(v.clone()));
                    self.update = Update::Downloading(0);
                }
                Update::Downloading(_) | Update::Installing => {}
                _ => self.effects.push(Effect::OpenDownload),
            },
            Setup(what) => {
                if self.setup.as_mut().is_some_and(|s| s.click(what)) {
                    self.effects.push(Effect::Setup(what));
                }
            }
            DateMode(add) => self.dates.add = add,
            Day(n) => {
                self.dates.from[self.choosing] = Date::from_number(n);
            }
            Months(n) => self.dates.view = self.dates.view.shift(0, n, 0),
            Subtract(s) => self.dates.subtract = s,
            Field(i) => self.dates.field = i,
            Step(i, d) => {
                self.dates.field = i;
                let c = &mut self.dates.count[i];
                *c = (*c + d).clamp(0, 99_999);
            }
            Set(o, v) => self.set(o, v),
            Tab(i) => {
                self.tab = i.min(TABS.len() - 1);
                self.scroll[3] = Scroll::default();
            }
            Back => self.go(self.before),
            Caption => {}
            Min => self.effects.push(Effect::Min),
            Max => self.effects.push(Effect::Max),
            // Half an install is worse than waiting for it.
            Close if self.setup.as_ref().is_some_and(|s| s.busy()) => {}
            Close => self.effects.push(Effect::Close),
        }
    }

    fn set(&mut self, o: Opt, v: u8) {
        let s = &mut self.calc.setup;
        match o {
            Opt::Lang => {
                self.lang = v.min(LANGS.len() as u8);
                lang::set(self.language());
            }
            Opt::Theme => self.theme = (v as usize).min(THEMES.len() - 1),
            Opt::Look => {
                self.look = v;
                self.effects.push(Effect::Look);
            }
            Opt::Accent => self.accent = (v as usize).min(ACCENTS.len() - 1),
            Opt::Angle => s.angle = [Angle::Deg, Angle::Rad, Angle::Gra][v.min(2) as usize],
            Opt::Format => {
                s.digits = match v {
                    0 => Digits::Norm1,
                    1 => Digits::Norm2,
                    2 => Digits::Fix(2),
                    _ => Digits::Sci(4),
                }
            }
            Opt::Places => match &mut s.digits {
                Digits::Fix(n) | Digits::Sci(n) => *n = v.min(9),
                _ => {}
            },
            Opt::Mark => s.comma = v == 1,
            Opt::Textbook => s.math = v == 0,
            Opt::Mixed => s.mixed = v == 1,
            Opt::Polar => s.polar = v == 1,
            Opt::Freq => {
                s.freq = v == 1;
                // The open data table has a column more or less now.
                if self.calc_page == Page::Stats {
                    self.calc.set_mode(Mode::Stat);
                }
            }
            Opt::Pin => {
                self.pinned = v == 1;
                self.effects.push(Effect::Pin(self.pinned));
            }
            Opt::Updates => self.auto_update = v == 1,
            Opt::Clear if !self.sure => self.sure = true,
            Opt::Clear => {
                self.sure = false;
                self.calc.clear(Clear::All);
                self.calc.simple = false;
                self.calc_page = Page::Scientific;
                self.memory.clear();
                self.graph = Graph::default();
            }
        }
    }

    /// Get out of an error or notice before typing goes on.
    fn resume(&mut self) {
        match self.calc.screen {
            // A calculation without a value starts over; anything else can be corrected.
            Screen::Error(Er::Math, _) | Screen::Message(_) => self.calc.cancel(),
            Screen::Error(..) => self.calc.press(Key::Left),
            _ => {}
        }
    }
    /// On the simple page an operator ends a root or power, so no arrow key is needed.
    fn leave_template(&mut self, t: T) {
        if self.page == Page::Standard && matches!(t, T::Add | T::Sub | T::Mul | T::Div) {
            let ed = &mut self.calc.ed;
            while !ed.path.is_empty() && ed.right() {}
            // A second operator replaces the first; only `×−` and `÷−` make sense together.
            while let Some(Node::T(o)) = ed.before() {
                match o {
                    T::Mul | T::Div if t == T::Sub => break,
                    T::Add | T::Sub | T::Mul | T::Div | T::Neg => ed.delete(),
                    _ => break,
                }
            }
        }
    }
    fn press(&mut self, k: Key) {
        if self.page == Page::Graphing {
            match k {
                Key::Eq => return self.select((self.graph.active + 1) % FUNCTIONS),
                Key::Ac => return self.calc.ed = Default::default(),
                Key::Up | Key::Down => {
                    let up = k == Key::Up;
                    if !self.calc.ed.vertical(up) {
                        let d = if up { FUNCTIONS - 1 } else { 1 };
                        self.select((self.graph.active + d) % FUNCTIONS);
                    }
                    return;
                }
                _ => {}
            }
        }
        if k == Key::Del {
            if let Screen::Error(Er::Math, _) = self.calc.screen {
                self.calc.press(Key::Left);
                return;
            }
            self.resume();
        }
        (self.calc.shift, self.calc.alpha) = (false, false);
        // After OFF, Enter and Esc do what ON does.
        let off = matches!(self.calc.screen, Screen::Off) && matches!(k, Key::Eq | Key::Ac);
        self.calc.press(if off { Key::On } else { k });
    }
    /// A key of the scientific keypad, with SHIFT or ALPHA if one was pressed before.
    fn face(&mut self, k: Key) {
        let held = (self.calc.shift, self.calc.alpha);
        let menu = match k {
            Key::N(d) if held.0 => match d {
                1 => Some(Page::Stats),
                2 => Some(Page::Complex),
                3 => Some(Page::Programmer),
                4 => Some(Page::Matrix),
                5 => Some(Page::Vector),
                _ => None,
            },
            _ => None,
        };
        let ready = matches!(self.calc.screen, Screen::Edit | Screen::Result(_) | Screen::Solved(..));
        match (k, menu) {
            // The menus of another mode: go there, which asks for its data first.
            (_, Some(p)) if ready && p.mode() != self.page.mode() => return self.go(p),
            (Key::Del, _) if matches!(self.calc.screen, Screen::Error(Er::Math, _)) => {
                return self.calc.press(Key::Left);
            }
            (Key::Shift | Key::Alpha | Key::Mode | Key::On | Key::Ac | Key::Eq, _) => {}
            (Key::Left | Key::Right | Key::Up | Key::Down, _) => {}
            _ => {
                self.resume();
                (self.calc.shift, self.calc.alpha) = held;
            }
        }
        if let (Screen::Confirm(c @ (Clear::Memory | Clear::All)), Key::Eq) = (&self.calc.screen, k) {
            self.memory.clear();
            if *c == Clear::All {
                self.graph = Graph::default();
            }
        }
        if k == Key::Sub && held == (false, false) {
            self.calc.type_minus();
        } else {
            self.calc.press(k);
        }
    }
    fn pick_cell(&mut self, r: usize, c: usize) {
        // Keep what was typed into the cell being left.
        if matches!(&self.calc.screen, Screen::Grid(g) if !g.entry.is_empty()) {
            self.calc.press(Key::Eq);
        }
        match &mut self.calc.screen {
            Screen::Grid(g) => (g.r, g.c) = (r.min(g.cells.len()), c),
            Screen::Table { r: i, c: j, .. } => (*i, *j) = (r, c),
            _ => {}
        }
    }
    fn can_store(&self) -> bool {
        self.calc.mode != Mode::Table
            && matches!(self.calc.screen, Screen::Edit | Screen::Result(_) | Screen::Solved(..))
    }
    fn recall(&mut self, i: usize) {
        if i >= self.memory.len() {
            return;
        }
        // A recalled value becomes the current memory.
        let v = self.memory.remove(i);
        self.calc.env.set_var('M', v.clone());
        self.memory.insert(0, v);
        self.resume();
        (self.calc.shift, self.calc.alpha) = (false, false);
        self.calc.press(Key::Rcl);
        self.calc.press(Key::MPlus);
        self.side = false;
    }

    /// Bring dependent state up to date after any input.
    fn after(&mut self) {
        let m = self.calc.env.var('M').clone();
        let zero = m.re.is_zero() && m.im.is_zero();
        match self.memory.first_mut() {
            Some(x) => *x = m,
            None if !zero => self.memory.push(m),
            None => {}
        }
        if self.page == Page::Graphing {
            self.calc.screen = Screen::Edit;
            self.graph.rows[self.graph.active] = self.calc.ed.root.clone();
        }
        // MODE and CLR can lead to a calculator with a page of its own.
        if self.page.mode().is_some_and(|m| m != self.calc.mode) {
            let mode = Some(self.calc.mode);
            let page = PAGES[1..].iter().map(|p| p.0).find(|p| p.mode() == mode);
            self.page = page.unwrap_or(Page::Scientific);
            self.calc_page = self.page;
        }
    }

    // ----------------------------------------------------------- converter

    fn pick_unit(&mut self, i: usize) {
        let Page::Convert(c) = self.page else { return };
        let side = self.choosing;
        if CATEGORIES[c].units.is_empty() {
            if let Some(code) = self.rates.codes().get(i) {
                self.conv.money[side] = code.clone();
            }
        } else if i < CATEGORIES[c].units.len() {
            self.conv.units[c][side] = i;
        }
    }
    /// The two values of the converter page.
    pub fn converted(&self) -> [Option<f64>; 2] {
        let Page::Convert(c) = self.page else { return [None; 2] };
        let v: f64 = self.conv.text.parse().unwrap_or(0.0);
        let (a, b) = (self.conv.side, 1 - self.conv.side);
        let r = if CATEGORIES[c].units.is_empty() {
            self.rates.convert(&self.conv.money[a], &self.conv.money[b], v)
        } else {
            let u = self.conv.units[c];
            Some(convert::convert(c, u[a], u[b], v))
        };
        let mut out = [Some(v); 2];
        out[b] = r;
        out
    }
    /// A character for the converter's number or the date page's counters.
    fn digit(&mut self, c: char) {
        if self.page == Page::Date {
            let n = &mut self.dates.count[self.dates.field];
            match c {
                '0'..='9' if *n < 10_000 => *n = *n * 10 + c as i32 - '0' as i32,
                '<' => *n /= 10,
                'C' => *n = 0,
                _ => {}
            }
            return;
        }
        let Page::Convert(cat) = self.page else { return };
        let fresh = std::mem::take(&mut self.conv.fresh);
        let s = &mut self.conv.text;
        if fresh && matches!(c, '0'..='9' | '.') {
            *s = "0".into();
        }
        let digits = s.chars().filter(char::is_ascii_digit).count();
        match c {
            '0'..='9' if s == "0" || s == "-0" => {
                s.pop();
                s.push(c);
            }
            '0'..='9' if digits < 15 => s.push(c),
            '.' if !s.contains('.') => s.push(c),
            // Only temperatures go below zero.
            '-' if cat == TEMPERATURE => {
                *s = match s.strip_prefix('-') {
                    Some(r) => r.to_string(),
                    None => format!("-{s}"),
                }
            }
            '<' => {
                s.pop();
                if s.is_empty() || s == "-" {
                    *s = "0".into();
                }
            }
            'C' => *s = "0".into(),
            _ => {}
        }
    }

    // ------------------------------------------------------------ keyboard

    /// A typed character.
    pub fn typed(&mut self, ch: char) {
        if self.setup.is_some() || self.drawer || self.popup.is_some() {
            return;
        }
        self.sure = false;
        self.down = Act::None;
        match self.page {
            Page::Settings => {
                if self.nav && self.search.chars().count() < 24 && !ch.is_control() {
                    self.search.push(ch);
                    self.find();
                }
            }
            Page::Date | Page::Convert(_) => {
                let c = if ch == ',' { '.' } else { ch };
                if c != 'C' && c != '<' {
                    self.digit(c);
                    self.down = Act::Digit(c);
                }
            }
            Page::Programmer => {
                let t = match ch {
                    '+' => T::Add,
                    '-' => T::Sub,
                    '*' | '×' => T::Mul,
                    '/' | '÷' => T::Div,
                    '%' => T::Mod,
                    '(' => T::LP,
                    ')' => T::RP,
                    '&' => T::And,
                    '|' => T::Or,
                    '^' => T::Xor,
                    '~' => T::Fn(crate::expr::F::Not),
                    '<' => T::Shl,
                    '>' => T::Shr,
                    '=' => return self.nav(Nav::Enter, false),
                    c => match c.to_digit(self.calc.radix) {
                        Some(d) => T::Digit(d as u8),
                        None => return,
                    },
                };
                self.act(Act::T(t));
                self.down = Act::T(t);
            }
            Page::Graphing if matches!(ch, '=' | 'h' | 'g' | 'i' | 'm' | ':') => {
                if ch == '=' {
                    self.press(Key::Eq);
                }
            }
            Page::Standard if ch.is_alphabetic() && !matches!(ch, 'r' | 'q') => {}
            Page::Standard if ch == 'r' => self.act(Act::Root),
            _ => {
                if ch != '=' {
                    self.resume();
                }
                match ch {
                    '+' => self.leave_template(T::Add),
                    '-' => self.leave_template(T::Sub),
                    '*' | '×' => self.leave_template(T::Mul),
                    '/' | '÷' => self.leave_template(T::Div),
                    _ => {}
                }
                if let Some(k) = input::typed(&mut self.calc, ch) {
                    self.down = if self.page.keypad() { Act::Face(k) } else { face(k) };
                }
            }
        }
        self.after();
    }

    pub fn nav(&mut self, n: Nav, shift: bool) {
        if let Some(s) = &self.setup {
            return match n {
                Nav::Enter => self.act(s.main_act()),
                Nav::Escape => self.act(Act::Close),
                _ => {}
            };
        }
        self.sure = false;
        self.down = Act::None;
        if n == Nav::Escape && (self.drawer || self.popup.is_some() || self.side) {
            self.popup = None;
            return self.act(Act::Away);
        }
        if self.drawer || self.popup.is_some() {
            return;
        }
        if self.page == Page::Settings {
            match n {
                Nav::Back => {
                    self.search.pop();
                    self.find();
                }
                Nav::Escape if self.search.is_empty() => self.act(Act::Back),
                Nav::Escape => self.search.clear(),
                _ => {}
            }
            return;
        }
        if self.page.mode().is_none() {
            let c = match n {
                Nav::Back => '<',
                Nav::Escape | Nav::Delete => 'C',
                Nav::F(9) => '-',
                _ => return,
            };
            self.digit(c);
            self.down = Act::Digit(c);
            return;
        }
        let k = match n {
            Nav::Enter => {
                if shift && self.page != Page::Graphing {
                    // Straight to a decimal result.
                    self.calc.shift = true;
                    self.calc.press(Key::Eq);
                    return self.after();
                }
                Key::Eq
            }
            Nav::Back => Key::Del,
            Nav::Escape => Key::Ac,
            Nav::Left => Key::Left,
            Nav::Right => Key::Right,
            Nav::Up => Key::Up,
            Nav::Down => Key::Down,
            Nav::Delete => {
                self.act(Act::ClearEntry);
                self.down = Act::ClearEntry;
                return self.after();
            }
            Nav::Home | Nav::End => {
                if let Some(e) = self.calc.active() {
                    if n == Nav::Home {
                        e.home()
                    } else {
                        e.end()
                    }
                }
                return;
            }
            Nav::F(9) => {
                self.act(Act::Negate);
                self.down = Act::Negate;
                return self.after();
            }
            Nav::F(f) if self.page == Page::Programmer => {
                let Some(r) = [16, 10, 8, 2].get((f as usize).wrapping_sub(5)) else { return };
                self.act(Act::Radix(*r));
                return self.after();
            }
            Nav::F(f @ 3..=5) if !matches!(self.page, Page::Standard | Page::Programmer) => {
                self.set(Opt::Angle, f - 3);
                return;
            }
            Nav::Tab if !matches!(self.page, Page::Graphing | Page::Standard) => Key::SD,
            _ => return,
        };
        self.press(k);
        self.down = if self.page.keypad() { Act::Face(k) } else { Act::Key(k) };
        self.after();
    }

    /// Show the first section that matches the search.
    fn find(&mut self) {
        let hit = |i: &usize| settings::found(*i, &self.search);
        if !hit(&self.tab) {
            if let Some(i) = (0..TABS.len()).find(hit) {
                self.act(Act::Tab(i));
            }
        }
    }

    /// Alt with a digit: the first pages, as in the Windows calculator.
    pub fn alt(&mut self, ch: char) {
        if self.setup.is_some() {
            return;
        }
        if let Some(d @ 1..=5) = ch.to_digit(10) {
            self.go(PAGES[d as usize - 1].0);
            self.after();
        }
    }
    /// Ctrl shortcuts apart from the clipboard.
    pub fn ctrl(&mut self, ch: char) {
        if self.setup.is_some() {
            return;
        }
        match ch {
            ',' if self.page == Page::Settings => return self.act(Act::Back),
            ',' => return self.go(Page::Settings),
            't' => return self.set(Opt::Pin, !self.pinned as u8),
            _ => {}
        }
        if !self.page.has_side() || self.drawer || self.popup.is_some() {
            return;
        }
        match ch {
            'h' => self.act(Act::Side(false)),
            'm' => self.act(Act::MemStore),
            'p' => self.act(Act::MemAdd(0, false)),
            'q' => self.act(Act::MemAdd(0, true)),
            'r' => self.act(Act::MemRecall(0)),
            'l' => self.act(Act::MemClear),
            _ => return,
        }
        self.after();
    }

    // ------------------------------------------------- pointer and clipboard

    /// Turn the wheel by `d` lines with the pointer at a pixel position.
    pub fn wheel(&mut self, x: f32, y: f32, d: f32) {
        if self.page == Page::Graphing && self.popup.is_none() && !self.drawer {
            let (x, y) = (x / self.k, y / self.k);
            if self.plot.has(x, y) {
                let (mx, my) = self.plot.mid();
                self.graph.zoom(0.85f64.powf(d as f64), (x - mx) as f64, (y - my) as f64);
            }
            return;
        }
        self.scroll_by(d * 48.0 * self.k);
    }
    /// Scroll the list on top by so many pixels.
    pub fn scroll_by(&mut self, d: f32) {
        let area = if self.popup.is_some() {
            2
        } else if self.drawer {
            0
        } else if self.page == Page::Settings {
            3
        } else {
            1
        };
        self.scroll[area].by(d / self.k);
    }
    /// The pointer moved by so many pixels with the button held on the plot.
    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.graph.pan((dx / self.k) as f64, (dy / self.k) as f64);
    }
    /// Returns whether the plot needs repainting.
    pub fn trace(&mut self, x: f32, y: f32) -> bool {
        let p = (x / self.k, y / self.k);
        let over = self.page == Page::Graphing && self.hover == Act::Plot;
        let had = self.graph.trace.is_some();
        self.graph.trace = over.then_some(p);
        over || had
    }

    pub fn copy_text(&self) -> Option<String> {
        if self.setup.is_some() {
            return None;
        }
        match self.page {
            Page::Date => Some(self.date_result().join("\n")),
            Page::Convert(c) => {
                let v = self.converted()[1 - self.conv.side]?;
                Some(convert::show(v, CATEGORIES[c].units.is_empty()))
            }
            Page::Settings | Page::Graphing => None,
            _ => self.calc.copy_text(),
        }
    }
    pub fn paste(&mut self, s: &str) {
        if self.setup.is_some() {
            return;
        }
        if self.page.mode().is_some() {
            self.resume();
            self.calc.paste(s);
            return self.after();
        }
        if let Page::Convert(c) = self.page {
            let n: String = s.trim().chars().filter(|c| !matches!(c, ',' | ' ')).take(20).collect();
            if let Ok(v) = n.parse::<f64>() {
                if v.is_finite() && (v >= 0.0 || c == TEMPERATURE) && !n.contains(['e', 'E', '+']) {
                    self.conv.text = n;
                }
            }
        }
    }
    /// Headline and detail of the date page.
    pub fn date_result(&self) -> Vec<String> {
        let d = &self.dates;
        if d.add {
            let s = if d.subtract { -1 } else { 1 };
            let [y, m, n] = d.count;
            return vec![d.from[0].shift(s * y, s * m, (s * n) as i64).long()];
        }
        let days = (d.from[1].number() - d.from[0].number()).abs();
        let mut v = vec![date::difference_text(d.from[0], d.from[1])];
        if days > 6 {
            v.push(lang::count("#day", days));
        }
        v
    }

    // --------------------------------------------------------- persistence

    pub fn save(&self) -> String {
        let calc = self.calc.save();
        let page = if self.page == Page::Settings { self.before } else { self.page };
        let mut out = format!(
            "{calc}page {}\ntheme {}\nlang {}\nlook {}\naccent {}\npin {}\nmoney {} {}\n",
            page.code(),
            THEMES[self.theme].id,
            self.lang.checked_sub(1).map_or("system", |i| LANGS[i as usize].0),
            self.look,
            self.accent,
            self.pinned as u8,
            self.conv.money[0],
            self.conv.money[1]
        );
        let num = |n: &Num| match n.as_rat() {
            Some(r) => format!("{}/{}", r.n, r.d),
            None => format!("{:e}", n.v),
        };
        out += &format!("updates {}\nchecked {}\n", self.auto_update as u8, self.checked);
        if let Update::Ready(v) | Update::DownloadFailed(v) = &self.update {
            out += &format!("found {v}\n");
        }
        for m in &self.memory {
            out += &format!("memory {} {}\n", num(&m.re), num(&m.im));
        }
        out
    }
    pub fn load(&mut self, text: &str) {
        self.calc.load(text);
        let num = |s: &str| -> Option<Num> {
            match s.split_once('/') {
                Some((a, b)) => Some(Num::rat(Rat::new(a.parse().ok()?, b.parse().ok()?)?)),
                None => Num::f(s.parse().ok()?).ck().ok(),
            }
        };
        let mut page = Page::Scientific;
        for line in text.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            match w.as_slice() {
                ["memory", re, im] if self.memory.len() < 50 => {
                    if let (Some(re), Some(im)) = (num(re), num(im)) {
                        self.memory.push(Cx::new(re, im));
                    }
                }
                ["money", a, b] => self.conv.money = [a.to_string(), b.to_string()],
                // Remembered between checks, until that version is installed.
                ["found", v] if update::newer(v, update::VERSION) => {
                    self.update = Update::Ready(v.to_string());
                }
                ["theme", v] => self.theme = THEMES.iter().position(|t| t.id == *v).unwrap_or(0),
                ["lang", v] => {
                    self.lang = LANGS.iter().position(|l| l.0 == *v).map_or(0, |i| i as u8 + 1);
                    lang::set(self.language());
                }
                ["checked", v] => self.checked = v.parse().unwrap_or(0),
                [k, v] => {
                    let Ok(n) = v.parse::<usize>() else { continue };
                    match *k {
                        "page" => page = Page::from_code(n),
                        "look" => self.look = n.min(2) as u8,
                        "accent" => self.accent = n.min(ACCENTS.len() - 1),
                        "pin" => self.pinned = n == 1,
                        "updates" => self.auto_update = n == 1,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        self.go(page);
        self.after();
    }
}

/// Unix time in seconds.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The on-screen key for a calculator key, to light it up.
fn face(k: Key) -> Act {
    Act::T(match k {
        Key::N(d) => T::Digit(d),
        Key::Dot => T::Dot,
        Key::Add => T::Add,
        Key::Sub => T::Sub,
        Key::Mul => T::Mul,
        Key::Div => T::Div,
        Key::LP => T::LP,
        Key::RP => T::RP,
        Key::Sq => T::Sq,
        k => return Act::Key(k),
    })
}
