//! Unread counts on folded rows (#722): a folded parent folder, or a
//! folded Folders heading, counts the unread mail of the folders it hides,
//! so mail a server-side filter files deep in the tree still shows.

use super::tree::{is_main_row, nests_in_inbox, path_is_under};
use super::*;

/// Whether a hidden folder's unread mail counts toward the row folded over
/// it: mail to read, not Sent (no chip), Drafts (its chip counts every
/// draft), Junk or Trash.
fn rolls_up(kind: FolderKind) -> bool {
    !matches!(
        kind,
        FolderKind::Sent | FolderKind::Drafts | FolderKind::Junk | FolderKind::Trash
    )
}

/// The folders a folder row's chip counts: the folder itself and, while
/// its node is folded, every folder under it that [`rolls_up`].
/// `containers` hold no mail and carry no ids of their own: never counted.
pub(super) fn chip_folders<'a>(
    folder: &Folder,
    folders: &'a [Folder],
    containers: &[String],
    collapsed: Option<&HashSet<String>>,
    h: &FolderHierarchy,
) -> Vec<&'a Folder> {
    let folded = collapsed.is_some_and(|c| c.contains(&folder.path));
    folders
        .iter()
        .filter(|g| !containers.contains(&g.path))
        .filter(|g| {
            g.path == folder.path
                || (folded && rolls_up(g.kind) && path_is_under(&g.path, &folder.path, h))
        })
        .collect()
}

/// The folders listed under an account's Folders heading, which its chip
/// counts while it is folded.
pub(super) fn heading_folders(section: &SectionData) -> Vec<&Folder> {
    let h = &section.hierarchy;
    let nest = nests_in_inbox(&section.folders, h);
    section
        .folders
        .iter()
        .filter(|f| !is_main_row(f, nest, h) && !section.containers.contains(&f.path))
        .filter(|f| rolls_up(f.kind))
        .collect()
}

fn show_count(label: &gtk::Label, n: u32) {
    label.set_text(&n.to_string());
    label.set_visible(n > 0);
}

impl Sidebar {
    /// The (account, folder) keys a folder chip counts, by the folding on
    /// screen now.
    pub(super) fn chip_keys(&self, account_id: u32, folder_id: u32) -> Vec<(u32, u32)> {
        let Some(s) = self.sections.iter().find(|s| s.account.id == account_id) else {
            return vec![(account_id, folder_id)];
        };
        let Some(f) = s
            .folders
            .iter()
            .find(|f| f.id == folder_id && !s.containers.contains(&f.path))
        else {
            return vec![(account_id, folder_id)];
        };
        chip_folders(
            f,
            &s.folders,
            &s.containers,
            self.tree_collapsed.get(&account_id),
            &s.hierarchy,
        )
        .iter()
        .map(|g| (account_id, g.id))
        .collect()
    }

    /// The keys a Folders heading chip counts: none while it is open.
    pub(super) fn heading_keys(&self, section: &SectionData) -> Vec<(u32, u32)> {
        if section.custom_expanded {
            return Vec::new();
        }
        heading_folders(section)
            .iter()
            .map(|f| (section.account.id, f.id))
            .collect()
    }

    /// Redraw the chips folding changes: each folder row's, from the
    /// counts mirrored in `sections`, and each Folders heading's.
    pub(super) fn refresh_fold_chips(&self) {
        for s in &self.sections {
            let aid = s.account.id;
            let collapsed = self.tree_collapsed.get(&aid);
            for f in &s.folders {
                if s.containers.contains(&f.path) {
                    continue;
                }
                let Some(label) = self.folder_badges.get(&(aid, f.id)) else {
                    continue;
                };
                let n = chip_folders(f, &s.folders, &s.containers, collapsed, &s.hierarchy)
                    .iter()
                    .map(|g| g.unread)
                    .fold(0u32, u32::saturating_add);
                show_count(label, n);
            }
            if let Some(label) = self.heading_badges.get(&aid) {
                let n = if s.custom_expanded {
                    0
                } else {
                    heading_folders(s)
                        .iter()
                        .map(|f| f.unread)
                        .fold(0u32, u32::saturating_add)
                };
                show_count(label, n);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slash() -> FolderHierarchy {
        FolderHierarchy::imap(Some('/'), Some(String::new()))
    }

    fn folder(id: u32, path: &str, kind: FolderKind, unread: u32) -> Folder {
        Folder {
            id,
            account_id: 1,
            name: path.rsplit('/').next().unwrap_or(path).to_string(),
            path: path.to_string(),
            kind,
            unread,
            total: 0,
            childless: false,
        }
    }

    fn sum(fs: &[&Folder]) -> u32 {
        fs.iter().map(|f| f.unread).sum()
    }

    #[test]
    fn a_folded_folder_counts_the_mail_it_hides() {
        let h = slash();
        let folders = vec![
            folder(1, "Lists", FolderKind::Custom, 2),
            folder(2, "Lists/Rust", FolderKind::Custom, 5),
            folder(3, "Lists/Rust/Old", FolderKind::Custom, 1),
            folder(4, "Listsmore", FolderKind::Custom, 7),
        ];
        let open = HashSet::new();
        assert_eq!(
            sum(&chip_folders(&folders[0], &folders, &[], Some(&open), &h)),
            2
        );
        assert_eq!(sum(&chip_folders(&folders[0], &folders, &[], None, &h)), 2);
        let folded: HashSet<String> = ["Lists".to_string()].into();
        // The sibling with a longer name is no child.
        assert_eq!(
            sum(&chip_folders(&folders[0], &folders, &[], Some(&folded), &h)),
            8
        );
        // A row under the fold keeps its own count.
        assert_eq!(
            sum(&chip_folders(&folders[1], &folders, &[], Some(&folded), &h)),
            5
        );
    }

    #[test]
    fn junk_trash_drafts_and_sent_stay_out_of_a_fold() {
        let h = slash();
        let folders = vec![
            folder(1, "INBOX", FolderKind::Inbox, 1),
            folder(2, "INBOX/Junk", FolderKind::Junk, 40),
            folder(3, "INBOX/Trash", FolderKind::Trash, 9),
            folder(4, "INBOX/Drafts", FolderKind::Drafts, 3),
            folder(5, "INBOX/Sent", FolderKind::Sent, 2),
            folder(6, "INBOX/Bills", FolderKind::Custom, 4),
        ];
        let folded: HashSet<String> = ["INBOX".to_string()].into();
        assert_eq!(
            sum(&chip_folders(&folders[0], &folders, &[], Some(&folded), &h)),
            5
        );
    }

    #[test]
    fn containers_are_never_counted() {
        let h = slash();
        let folders = vec![
            folder(0, "Shared", FolderKind::Custom, 0),
            folder(0, "Shared/u@x", FolderKind::Custom, 0),
            folder(7, "Shared/u@x/INBOX", FolderKind::Custom, 3),
        ];
        let containers = vec!["Shared".to_string(), "Shared/u@x".to_string()];
        let folded: HashSet<String> = ["Shared".to_string()].into();
        let got = chip_folders(&folders[0], &folders, &containers, Some(&folded), &h);
        assert_eq!(got.iter().map(|f| f.id).collect::<Vec<_>>(), [7]);
    }
}
