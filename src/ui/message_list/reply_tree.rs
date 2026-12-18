//! A conversation as a reply tree (#820): which message each one answers,
//! worked out from the Message-IDs the messages already carry. A patch
//! series read in time order mixes the replies to every patch together;
//! read as a tree, each reply sits under the message it answers.

use crate::models::Message;
use std::borrow::Borrow;
use std::collections::HashMap;

/// One message's place in its conversation's reply tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Twig {
    /// Where the message is among the members the tree was made from.
    pub(super) at: usize,
    /// How far under the conversation's row it sits: the row is 0, a reply
    /// to it 1, a reply to that 2.
    pub(super) depth: u16,
    /// The member it answers, by the same index.
    pub(super) parent: Option<usize>,
    /// How many members answer it.
    pub(super) replies: u16,
}

/// The members of one conversation, head first and the rest in time order
/// (as the list keeps them), in tree order: each message followed by the
/// replies to it, oldest first, each with theirs.
///
/// A message answers the nearest of its references the conversation holds:
/// its References header lists the whole ancestry, parent last, so a reply
/// whose parent was deleted or filed somewhere not listed hangs off its
/// grandparent rather than off nothing. The head is the root whatever it
/// references, since it is the row everything else hangs under. A reply
/// that answers nothing here (its parent and every ancestor missing) sits
/// directly under the head, after the head's own replies.
pub(super) fn reply_tree<M: Borrow<Message>>(members: &[M]) -> Vec<Twig> {
    let n = members.len();
    if n == 0 {
        return Vec::new();
    }
    // The first holder of an id wins: the same message filed twice is one
    // place in the tree, and the second copy hangs under what it answers.
    let mut by_id: HashMap<&str, usize> = HashMap::with_capacity(n);
    for (i, m) in members.iter().enumerate() {
        let id = m.borrow().message_id.as_str();
        if !id.is_empty() {
            by_id.entry(id).or_insert(i);
        }
    }
    let mut parent: Vec<Option<usize>> = members
        .iter()
        .enumerate()
        .map(|(i, m)| {
            m.borrow()
                .references
                .split_whitespace()
                .rev()
                .find_map(|r| by_id.get(r).copied().filter(|&p| p != i))
        })
        .collect();
    parent[0] = None;
    // Headers that reference each other in a loop would make a tree with
    // no way in: the loop is cut where it is first met.
    for i in 1..n {
        let mut p = parent[i];
        let mut steps = 0;
        while let Some(q) = p {
            if q == i {
                parent[i] = None;
                break;
            }
            steps += 1;
            if steps > n {
                break;
            }
            p = parent[q];
        }
    }
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, p) in parent.iter().enumerate() {
        if let Some(p) = *p {
            children[p].push(i);
        }
    }
    // The head first, then what answers nothing here, under it.
    let roots = std::iter::once((0, 0u16))
        .chain((1..n).filter(|&i| parent[i].is_none()).map(|i| (i, 1)));
    let mut out = Vec::with_capacity(n);
    for (root, depth) in roots {
        let mut stack = vec![(root, depth)];
        while let Some((at, depth)) = stack.pop() {
            out.push(Twig {
                at,
                depth,
                parent: parent[at].or((depth == 1 && at != 0).then_some(0)),
                replies: children[at].len() as u16,
            });
            for &c in children[at].iter().rev() {
                stack.push((c, depth.saturating_add(1)));
            }
        }
    }
    out
}

/// The members `at` and everything under it, by index, in tree order: the
/// branch the reader shows when that reply is picked out of the list.
pub(super) fn branch(tree: &[Twig], at: usize) -> Vec<usize> {
    let Some(start) = tree.iter().position(|t| t.at == at) else {
        return Vec::new();
    };
    let depth = tree[start].depth;
    std::iter::once(at)
        .chain(
            tree[start + 1..]
                .iter()
                .take_while(|t| t.depth > depth)
                .map(|t| t.at),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::test_util::msg;

    fn m(uid: u32, id: &str, refs: &str) -> Message {
        let mut m = msg(1, 1, uid);
        m.message_id = id.into();
        m.references = refs.into();
        m
    }

    /// (index, depth) in tree order.
    fn shape(tree: &[Twig]) -> Vec<(usize, u16)> {
        tree.iter().map(|t| (t.at, t.depth)).collect()
    }

    /// The reporter's patch series: replies to each patch under that
    /// patch, whatever order they came in.
    #[test]
    fn a_patch_series_hangs_each_reply_under_its_patch() {
        let members = [
            m(1, "p0", ""),
            m(2, "p1", "p0"),
            m(3, "p2", "p0"),
            m(4, "p3", "p0"),
            m(5, "r3", "p0 p3"),
            m(6, "r2", "p0 p2"),
            m(7, "r1", "p0 p1"),
            m(8, "rr3", "p0 p3 r3"),
            m(9, "rr1", "p0 p1 r1"),
        ];
        let tree = reply_tree(&members);
        assert_eq!(
            shape(&tree),
            vec![
                (0, 0),
                (1, 1),
                (6, 2),
                (8, 3),
                (2, 1),
                (5, 2),
                (3, 1),
                (4, 2),
                (7, 3),
            ]
        );
        assert_eq!(tree[0].replies, 3);
        assert_eq!(tree[1].replies, 1);
        assert_eq!(tree[3].replies, 0);
        assert_eq!(tree[2].parent, Some(1));
        assert_eq!(branch(&tree, 3), vec![3, 4, 7]);
        assert_eq!(branch(&tree, 8), vec![8]);
    }

    /// In-Reply-To added after a References that leaves it out is the
    /// parent: it is the last link the list keeps.
    #[test]
    fn the_last_reference_held_is_the_parent() {
        let members = [m(1, "a", ""), m(2, "b", "a"), m(3, "c", "a b"), m(4, "d", "a c b")];
        let tree = reply_tree(&members);
        assert_eq!(shape(&tree), vec![(0, 0), (1, 1), (2, 2), (3, 2)]);
    }

    /// A reply whose parent is not listed hangs off the nearest ancestor
    /// that is, and one with none at all goes under the head.
    #[test]
    fn missing_parents_fall_back_to_ancestors_then_the_head() {
        let members = [
            m(1, "a", ""),
            m(2, "c", "a b"),
            m(3, "x", "gone"),
            m(4, "y", "gone x"),
            m(5, "", "zzz"),
        ];
        let tree = reply_tree(&members);
        assert_eq!(shape(&tree), vec![(0, 0), (1, 1), (2, 1), (3, 2), (4, 1)]);
        assert_eq!(tree[2].parent, Some(0));
        assert_eq!(tree[3].parent, Some(2));
    }

    /// The head stays the root even when it references a later member, and
    /// headers that loop do not hang the tree.
    #[test]
    fn the_head_is_the_root_and_loops_are_cut() {
        let members = [m(1, "a", "b"), m(2, "b", "a"), m(3, "c", "d"), m(4, "d", "c")];
        let tree = reply_tree(&members);
        assert_eq!(tree.len(), 4);
        assert_eq!(tree[0], Twig { at: 0, depth: 0, parent: None, replies: 1 });
        assert_eq!(shape(&tree), vec![(0, 0), (1, 1), (2, 1), (3, 2)]);
    }

    #[test]
    fn a_conversation_of_one_is_its_head() {
        assert_eq!(shape(&reply_tree(&[m(1, "a", "")])), vec![(0, 0)]);
        assert!(reply_tree::<Message>(&[]).is_empty());
    }
}
