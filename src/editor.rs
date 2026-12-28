//! The expression editor: a tree of nodes with a cursor.

use crate::expr::{Node, Row, K, T};

#[derive(Clone, Default, Debug)]
pub struct Editor {
    pub root: Row,
    /// Node index and slot for each level the cursor is nested in.
    pub path: Vec<(usize, usize)>,
    pub pos: usize,
}

fn count(r: &Row) -> usize {
    r.iter()
        .map(|n| match n {
            Node::T(_) => 1,
            Node::B(_, s) => 1 + s.iter().map(count).sum::<usize>(),
        })
        .sum()
}

impl Editor {
    pub fn from_row(root: Row, at_end: bool) -> Editor {
        let pos = if at_end { root.len() } else { 0 };
        Editor { root, path: vec![], pos }
    }
    pub fn is_empty(&self) -> bool {
        self.root.is_empty()
    }
    pub fn full(&self) -> bool {
        count(&self.root) >= 150
    }
    fn row_at(&self, depth: usize) -> &Row {
        let mut r = &self.root;
        for (i, s) in &self.path[..depth] {
            let Node::B(_, slots) = &r[*i] else { unreachable!() };
            r = &slots[*s];
        }
        r
    }
    pub fn row(&self) -> &Row {
        self.row_at(self.path.len())
    }
    fn row_mut(&mut self) -> &mut Row {
        let mut r = &mut self.root;
        for (i, s) in &self.path {
            let Node::B(_, slots) = &mut r[*i] else { unreachable!() };
            r = &mut slots[*s];
        }
        r
    }
    /// The token before the cursor.
    pub fn before(&self) -> Option<&Node> {
        self.pos.checked_sub(1).map(|i| &self.row()[i])
    }
    pub fn insert(&mut self, t: T) {
        if self.full() {
            return;
        }
        let p = self.pos;
        self.row_mut().insert(p, Node::T(t));
        self.pos += 1;
    }
    pub fn insert_nodes(&mut self, nodes: Row) {
        if count(&self.root) + count(&nodes) > 150 {
            return;
        }
        let (p, n) = (self.pos, nodes.len());
        self.row_mut().splice(p..p, nodes);
        self.pos += n;
    }
    /// Insert a template; `first` pre-fills its first slot.
    pub fn insert_block(&mut self, k: K, first: Row) {
        // Deep nesting would not fit the display (or the parser's limit).
        if self.full() || self.path.len() >= 10 {
            return;
        }
        let mut slots = vec![Row::new(); k.slots()];
        // The value under a root goes in the second slot.
        let into = if k == K::Root || k == K::LogB { 1 } else { 0 };
        let filled = !first.is_empty();
        slots[if filled { into } else { 0 }] = first;
        let p = self.pos;
        self.row_mut().insert(p, Node::B(k, slots));
        // Continue in the next slot that needs input.
        let next = (filled && into == 0) as usize;
        if next < k.slots() {
            self.path.push((p, next));
            self.pos = 0;
        } else {
            self.pos = p + 1;
        }
    }
    /// Remove and return the operand that ends at the cursor.
    pub fn take_before(&mut self) -> Row {
        let start = operand_start(self.row(), self.pos);
        let end = self.pos;
        self.pos = start;
        self.row_mut().drain(start..end).collect()
    }
    /// Remove and return the operand that starts at the cursor.
    pub fn take_after(&mut self) -> Row {
        let end = operand_end(self.row(), self.pos);
        let start = self.pos;
        self.row_mut().drain(start..end).collect()
    }
    pub fn toggle_sign(&mut self) {
        let start = operand_start(self.row(), self.pos);
        let neg = Node::T(T::Neg);
        if start > 0 && self.row()[start - 1] == neg {
            self.row_mut().remove(start - 1);
            self.pos -= 1;
        } else if !self.full() {
            self.row_mut().insert(start, neg);
            self.pos += 1;
        }
    }
    pub fn delete(&mut self) {
        if self.pos > 0 {
            let p = self.pos - 1;
            if let Node::B(_, s) = &self.row()[p] {
                if s.iter().any(|r| !r.is_empty()) {
                    // Step inside instead of throwing the contents away.
                    let i = s.iter().rposition(|r| !r.is_empty()).unwrap();
                    let len = s[i].len();
                    self.path.push((p, i));
                    self.pos = len;
                    return;
                }
            }
            self.row_mut().remove(p);
            self.pos = p;
        } else if let Some((i, slot)) = self.path.pop() {
            // At the start of a slot: dissolve the template, keep its contents.
            let Node::B(_, s) = self.row_mut().remove(i) else { unreachable!() };
            let before: usize = s[..slot].iter().map(|r| r.len()).sum();
            let flat: Row = s.into_iter().flatten().collect();
            self.row_mut().splice(i..i, flat);
            self.pos = i + before;
        }
    }
    pub fn left(&mut self) -> bool {
        if self.pos > 0 {
            self.pos -= 1;
            if let Node::B(k, s) = &self.row()[self.pos] {
                let last = *order(*k).last().unwrap();
                let len = s[last].len();
                self.path.push((self.pos, last));
                self.pos = len;
            }
            return true;
        }
        let Some((i, slot)) = self.path.pop() else { return false };
        let Node::B(k, s) = &self.row()[i] else { unreachable!() };
        let ord = order(*k);
        let at = ord.iter().position(|o| *o == slot).unwrap();
        if at > 0 {
            let len = s[ord[at - 1]].len();
            self.path.push((i, ord[at - 1]));
            self.pos = len;
        } else {
            self.pos = i;
        }
        true
    }
    pub fn right(&mut self) -> bool {
        if self.pos < self.row().len() {
            if let Node::B(k, _) = &self.row()[self.pos] {
                self.path.push((self.pos, order(*k)[0]));
                self.pos = 0;
            } else {
                self.pos += 1;
            }
            return true;
        }
        let Some((i, slot)) = self.path.pop() else { return false };
        let Node::B(k, _) = &self.row()[i] else { unreachable!() };
        let ord = order(*k);
        let at = ord.iter().position(|o| *o == slot).unwrap();
        if at + 1 < ord.len() {
            self.path.push((i, ord[at + 1]));
            self.pos = 0;
        } else {
            self.pos = i + 1;
        }
        true
    }
    pub fn vertical(&mut self, up: bool) -> bool {
        for d in (0..self.path.len()).rev() {
            let (i, slot) = self.path[d];
            let Node::B(k, s) = &self.row_at(d)[i] else { unreachable!() };
            let to = match (k, slot, up) {
                (K::Frac, 1, true) | (K::LogB, 0, true) => (*k == K::LogB) as usize,
                (K::Frac, 0, false) => 1,
                (K::LogB, 1, false) => 0,
                (K::Mixed, 2, true) => 1,
                (K::Mixed, 1, false) => 2,
                (K::Root, 1, true) => 0,
                (K::Root, 0, false) => 1,
                (K::Diff, 0, false) => 1,
                (K::Diff, 1, true) => 0,
                (K::Int | K::Sum, 0 | 1, true) => 2,
                (K::Int | K::Sum, 0 | 2, false) => 1,
                (K::Pow | K::TenP | K::EP, 0, false) => {
                    self.path.truncate(d);
                    self.pos = i + 1;
                    return true;
                }
                _ => continue,
            };
            let len = s[to].len();
            let nested = d + 1 < self.path.len();
            self.path.truncate(d);
            self.path.push((i, to));
            self.pos = if nested { len } else { self.pos.min(len) };
            return true;
        }
        false
    }
    pub fn home(&mut self) {
        self.path.clear();
        self.pos = 0;
    }
    pub fn end(&mut self) {
        self.path.clear();
        self.pos = self.root.len();
    }
}

/// Slots in the order the left and right keys visit them.
fn order(k: K) -> &'static [usize] {
    match k.slots() {
        3 => &[0, 1, 2],
        2 => &[0, 1],
        _ => &[0],
    }
}

fn opens(n: &Node) -> bool {
    matches!(n, Node::T(T::LP | T::Fn(_) | T::PowL | T::RootL))
}

fn is_number(n: &Node) -> bool {
    matches!(n, Node::T(T::Digit(_) | T::Dot | T::Exp))
}

fn is_atom(n: &Node) -> bool {
    match n {
        Node::B(k, _) => *k != K::Pow,
        Node::T(t) => matches!(
            t,
            T::Var(_)
                | T::Ans
                | T::Pi
                | T::E
                | T::I
                | T::Ran
                | T::Const(_)
                | T::Mat(_)
                | T::Vct(_)
                | T::Stat(_)
        ),
    }
}

fn operand_start(r: &Row, end: usize) -> usize {
    let mut i = end;
    while i > 0 && matches!(r[i - 1], Node::T(T::Sq | T::Cube | T::Inv | T::Fact) | Node::B(K::Pow, _)) {
        i -= 1;
    }
    if i == 0 {
        return end;
    }
    if is_number(&r[i - 1]) {
        while i > 0 && is_number(&r[i - 1]) {
            i -= 1;
        }
        return i;
    }
    if is_atom(&r[i - 1]) {
        return i - 1;
    }
    if r[i - 1] == Node::T(T::RP) {
        let mut depth = 0;
        for j in (0..i).rev() {
            depth += (r[j] == Node::T(T::RP)) as i32 - opens(&r[j]) as i32;
            if depth == 0 {
                return j;
            }
        }
    }
    end
}

fn operand_end(r: &Row, start: usize) -> usize {
    let mut i = start;
    if i >= r.len() {
        return i;
    }
    if is_number(&r[i]) {
        while i < r.len() && is_number(&r[i]) {
            i += 1;
        }
    } else if is_atom(&r[i]) {
        i += 1;
    } else if opens(&r[i]) {
        let mut depth = 0;
        while i < r.len() {
            depth += opens(&r[i]) as i32 - (r[i] == Node::T(T::RP)) as i32;
            i += 1;
            if depth == 0 {
                break;
            }
        }
    }
    i
}
