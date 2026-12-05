//! How the files shown beside the explorer are laid out: panes, each with
//! one file, set side by side or one above another. A file opens in the
//! pane the person used last; splitting puts a new pane to the right of
//! that one, or under it; and a pane closed gives its room back to those
//! beside it. The layout is a tree: a pane, or a split of several along
//! one side, any of which may be split again the other way.

/// One pane, for as long as the explorer is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaneId(pub u64);

/// Where a split puts its next pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Right,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Pane(PaneId),
    /// Panes, or splits the other way, one after another along `side`.
    Split {
        id: u64,
        side: Side,
        children: Vec<Node>,
    },
}

impl Node {
    /// What tells it from the others in the split it is in, as the size
    /// it was dragged to there is kept by. The size is along that split,
    /// so it means nothing once the node is in another.
    pub fn key_in(&self, split: u64) -> String {
        match self {
            Node::Pane(pane) => format!("split-{split}/pane-{}", pane.0),
            Node::Split { id, .. } => format!("split-{split}/split-{id}"),
        }
    }

    fn keys(&self, found: &mut Vec<String>) {
        if let Node::Split { id, children, .. } = self {
            for child in children {
                found.push(child.key_in(*id));
                child.keys(found);
            }
        }
    }

    fn panes(&self, found: &mut Vec<PaneId>) {
        match self {
            Node::Pane(pane) => found.push(*pane),
            Node::Split { children, .. } => {
                for child in children {
                    child.panes(found);
                }
            }
        }
    }

    /// Puts `new` after `target` along `side`: beside it in a split that
    /// already goes that way, else in a split of the two in its place.
    fn insert(&mut self, target: PaneId, side: Side, new: PaneId, split: u64) -> bool {
        match self {
            Node::Pane(pane) if *pane == target => {
                *self = Node::Split {
                    id: split,
                    side,
                    children: vec![Node::Pane(target), Node::Pane(new)],
                };

                true
            }

            Node::Pane(_) => false,

            Node::Split {
                side: along,
                children,
                ..
            } => {
                let beside = children
                    .iter()
                    .position(|child| *child == Node::Pane(target));

                if let Some(position) = beside.filter(|_| *along == side) {
                    children.insert(position + 1, Node::Pane(new));

                    return true;
                }

                children
                    .iter_mut()
                    .any(|child| child.insert(target, side, new, split))
            }
        }
    }

    /// The node without `target`: nothing when it was that pane, and what
    /// is left of a split in its place when one child is.
    fn without(self, target: PaneId) -> Option<Node> {
        match self {
            Node::Pane(pane) if pane == target => None,
            Node::Pane(_) => Some(self),

            Node::Split { id, side, children } => {
                let mut left: Vec<Node> = children
                    .into_iter()
                    .filter_map(|child| child.without(target))
                    .collect();

                match left.len() {
                    0 => None,
                    1 => left.pop(),
                    _ => Some(Node::Split {
                        id,
                        side,
                        children: left,
                    }),
                }
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct Layout {
    root: Option<Node>,
    /// The pane used last, which a file opens in and a split starts from.
    focused: Option<PaneId>,
    /// How many panes and splits there have been, which numbers the next.
    made: u64,
}

impl Layout {
    pub fn root(&self) -> Option<&Node> {
        self.root.as_ref()
    }

    pub fn focused(&self) -> Option<PaneId> {
        self.focused
    }

    /// The panes, in the order they show: left to right, top to bottom.
    pub fn panes(&self) -> Vec<PaneId> {
        let mut found = Vec::new();

        if let Some(root) = &self.root {
            root.panes(&mut found);
        }

        found
    }

    /// The keys of every node in its split, which are those a size can
    /// still be kept by.
    pub fn keys(&self) -> Vec<String> {
        let mut found = Vec::new();

        if let Some(root) = &self.root {
            root.keys(&mut found);
        }

        found
    }

    /// Makes a pane the one used last, when there is such a pane.
    pub fn focus(&mut self, pane: PaneId) {
        if self.panes().contains(&pane) {
            self.focused = Some(pane);
        }
    }

    /// The pane a file opens in: the one used last, or the first, made
    /// now, when there is none.
    pub fn open(&mut self) -> PaneId {
        if let Some(focused) = self.focused {
            return focused;
        }

        let pane = self.make();

        self.root = Some(Node::Pane(pane));
        self.focused = Some(pane);

        pane
    }

    /// A new pane to the right of the one used last, or under it, which
    /// becomes the one used last. With no pane yet, it is the first.
    pub fn split(&mut self, side: Side) -> PaneId {
        let (Some(root), Some(focused)) = (&mut self.root, self.focused) else {
            return self.open();
        };

        self.made += 2;

        let pane = PaneId(self.made - 1);

        root.insert(focused, side, pane, self.made);
        self.focused = Some(pane);

        pane
    }

    /// Takes a pane away. The one before it is used next, or the first
    /// left.
    pub fn close(&mut self, pane: PaneId) {
        let before = self.panes();

        let Some(position) = before.iter().position(|shown| *shown == pane) else {
            return;
        };

        self.root = self.root.take().and_then(|root| root.without(pane));

        if self.focused == Some(pane) {
            let left = self.panes();

            self.focused = left.get(position.saturating_sub(1)).copied();
        }
    }

    fn make(&mut self) -> PaneId {
        self.made += 1;

        PaneId(self.made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_opens_in_the_pane_used_last() {
        let mut layout = Layout::default();
        let first = layout.open();

        assert_eq!(layout.open(), first);
        assert_eq!(layout.root(), Some(&Node::Pane(first)));

        let second = layout.split(Side::Right);

        assert_eq!(layout.open(), second);

        layout.focus(first);

        assert_eq!(layout.open(), first);
    }

    #[test]
    fn splits_the_same_way_stay_in_one_row() {
        let mut layout = Layout::default();
        let first = layout.open();
        let second = layout.split(Side::Right);
        let third = layout.split(Side::Right);

        assert_eq!(layout.panes(), [first, second, third]);
        assert!(matches!(
            layout.root(),
            Some(Node::Split { side: Side::Right, children, .. }) if children.len() == 3
        ));

        // A pane goes after the one used last, not at the end.
        layout.focus(first);

        let fourth = layout.split(Side::Right);

        assert_eq!(layout.panes(), [first, fourth, second, third]);
    }

    #[test]
    fn a_split_the_other_way_nests_in_the_pane_it_starts_from() {
        let mut layout = Layout::default();
        let first = layout.open();
        let second = layout.split(Side::Right);
        let under = layout.split(Side::Down);

        assert_eq!(layout.panes(), [first, second, under]);

        let Some(Node::Split { children, .. }) = layout.root() else {
            panic!("the root is a split");
        };

        assert_eq!(children[0], Node::Pane(first));
        assert!(matches!(
            &children[1],
            Node::Split { side: Side::Down, children, .. }
                if *children == [Node::Pane(second), Node::Pane(under)]
        ));
    }

    #[test]
    fn closing_a_pane_gives_its_room_back() {
        let mut layout = Layout::default();
        let first = layout.open();
        let second = layout.split(Side::Right);
        let under = layout.split(Side::Down);

        // The split of two is one pane again.
        layout.close(under);

        assert_eq!(layout.panes(), [first, second]);
        assert_eq!(layout.focused(), Some(second));

        layout.close(first);

        assert_eq!(layout.root(), Some(&Node::Pane(second)));
        assert_eq!(layout.focused(), Some(second));

        layout.close(second);

        assert_eq!(layout.root(), None);
        assert_eq!(layout.focused(), None);

        // The next file starts over.
        assert_ne!(layout.open(), second);
    }

    #[test]
    fn a_size_is_kept_by_the_split_a_node_is_in() {
        let mut layout = Layout::default();
        let first = layout.open();
        let second = layout.split(Side::Right);
        let under = layout.split(Side::Down);

        let before = layout.keys();

        assert_eq!(before.len(), 4);
        assert!(before.iter().all(|key| key.starts_with("split-")));

        // Once the split under is gone, the pane left of it is in the
        // split across, where a size along the other one means nothing.
        layout.close(under);

        let after = layout.keys();

        assert_eq!(after.len(), 2);
        assert!(
            after
                .iter()
                .any(|key| key.ends_with(&format!("pane-{}", second.0)))
        );
        assert!(
            after
                .iter()
                .any(|key| key.ends_with(&format!("pane-{}", first.0)))
        );
        assert!(
            !before
                .iter()
                .filter(|key| key.ends_with(&format!("pane-{}", second.0)))
                .any(|key| after.contains(key))
        );
    }
}
