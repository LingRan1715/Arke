//! The desktop uses Explorer's menu state, popup renderer, keyboard navigation and icons.
//! Actions that target a real desktop use the desktop selection instead of Arke's active tab.
use super::{
    ContextMenu, Icon, MenuCommand as C, MenuEntry as E, action, checked_item, item, item_if, lab,
    own_access,
};
use crate::shell::Shell;
use crate::{desktop::Action as A, explorer::Explorer, platform::windows::desktop::Selection};
use gpui::{Context, Point, Window};

fn row(title: &'static str, cmd: A) -> E {
    let name = match cmd {
        A::Refresh => "refresh",
        A::CopyPath => "copy_path",
        A::Terminal => "terminal",
        A::Properties => "props",
        A::More => "more",
        A::Open => "open",
        A::NewFolder => "new_folder",
        A::ChooseApp => "open_with",
        _ => return item(title, None, C::Desktop(cmd)),
    };
    let shortcut = match cmd {
        A::Refresh => Some("F5"),
        A::Properties => Some("Alt+Enter"),
        _ => None,
    };
    item(lab(name, title), shortcut, C::Desktop(cmd))
}
fn sub(title: &'static str, children: Vec<E>, icon: Option<Icon>) -> E {
    let key = match title {
        "新建" => "new",
        "查看" => "view",
        _ => "sort_by",
    };
    E::Submenu {
        label: title.into(),
        access: own_access(key, title, None),
        enabled: true,
        icon: None,
        glyph: icon,
        children,
        shell: false,
        lazy: None,
        key: None,
        pin: None,
    }
}

fn entries(sel: &Selection, can_paste: bool) -> Vec<E> {
    let mut items = if sel.virtual_items {
        if sel.targets.len() == 1 {
            vec![
                row("打开", A::VirtualOpen),
                row("属性", A::VirtualProperties),
            ]
        } else {
            vec![row("在 Arke 中打开桌面", A::Desktop)]
        }
    } else if sel.targets.is_empty() {
        let sizes = [("大图标", 96), ("中等图标", 48), ("小图标", 32)]
            .into_iter()
            .map(|(label, size)| {
                checked_item(label, None, C::Desktop(A::Size(size)), sel.size == size)
            })
            .collect();
        let sort = ["名称", "大小", "项目类型", "修改日期"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| row(label, A::Sort(i)))
            .collect();
        vec![
            sub(
                "新建",
                vec![row("文件夹", A::NewFolder), row("文本文档", A::NewText)],
                Some(Icon::Plus),
            ),
            item_if(
                can_paste,
                lab("paste", "粘贴"),
                Some("Ctrl+V"),
                C::Desktop(A::Paste),
            ),
            E::Separator,
            sub("查看", sizes, Some(Icon::ViewGrid)),
            sub("排序方式", sort, Some(Icon::Sort)),
            row("刷新", A::Refresh),
            E::Separator,
            row("复制路径", A::CopyPath),
            row("在 Arke 中打开桌面", A::Desktop),
            row("在终端中打开", A::Terminal),
            E::Separator,
            row("显示设置", A::Display),
            row("个性化", A::Personalize),
        ]
    } else {
        let mut items = vec![];
        if let [(_, dir)] = sel.targets.as_slice() {
            items.push(row(
                if *dir {
                    "用 Arke 打开文件夹"
                } else {
                    "打开"
                },
                A::Open,
            ));
            if *dir {
                items.push(row("在终端中打开", A::Terminal));
            } else {
                items.push(row("打开方式…", A::ChooseApp));
            }
        }
        if sel
            .targets
            .iter()
            .all(|(p, _)| p.parent() == sel.targets[0].0.parent())
        {
            items.push(row("在 Arke 中显示", A::Reveal));
        } else {
            items.push(row("在 Arke 中打开桌面", A::Desktop));
        }
        items.push(E::Separator);
        items.push(row("复制路径", A::CopyPath));
        items.push(row("属性", A::Properties));
        items
    };
    items.extend([E::Separator, row("更多选项", A::More)]);
    if sel.virtual_items {
        return items;
    }
    if sel.targets.is_empty() {
        items.push(row("退出 Arke 桌面菜单", A::Exit));
    } else {
        let mut actions = vec![
            action("剪切", C::Desktop(A::Cut), true),
            action("复制", C::Desktop(A::Copy), true),
        ];
        if sel.targets.len() == 1 {
            actions.push(action("重命名", C::Desktop(A::Rename), true));
        }
        items.push(E::Actions(actions));
    }
    items
}

impl Explorer {
    pub(crate) fn desktop_menu(
        &mut self,
        at: (i32, i32),
        sel: Selection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.release_shell_menu();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let menu = ContextMenu::new(
            Point::default(),
            entries(&sel, crate::platform::SystemShell.clipboard_has_files()),
            focus,
            sel.targets,
        );
        self.show_menu(menu, window, cx);
        if let Some(menu) = self.context_menu.open.as_mut() {
            menu.at = at;
        }
    }
}

pub(super) const fn glyph(action: A) -> Option<Icon> {
    Some(match action {
        A::Open => Icon::Open,
        A::Desktop => Icon::Folder,
        A::Cut => Icon::Cut,
        A::Copy => Icon::Copy,
        A::Paste => Icon::Paste,
        A::Rename => Icon::Rename,
        A::CopyPath => Icon::CopyPath,
        A::Terminal => Icon::Terminal,
        A::Properties => Icon::Info,
        A::Refresh => Icon::Refresh,
        A::Display => Icon::Settings,
        A::Personalize => Icon::Image,
        A::NewFolder => Icon::FolderPlus,
        A::NewText => Icon::Plus,
        A::More => Icon::More,
        A::Reveal => Icon::Folder,
        A::ChooseApp => Icon::OpenWith,
        A::Exit => Icon::Power,
        A::VirtualOpen => Icon::Open,
        A::VirtualProperties => Icon::Info,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn commands(rows: &[E]) -> Vec<A> {
        let mut result = Vec::new();
        for row in rows {
            match row {
                E::Item(item) if item.enabled => {
                    if let C::Desktop(a) = item.command {
                        result.push(a)
                    }
                }
                E::Actions(items) => {
                    for item in items {
                        if let C::Desktop(a) = item.command {
                            result.push(a)
                        }
                    }
                }
                E::Submenu { children, .. } => result.extend(commands(children)),
                _ => {}
            }
        }
        result
    }

    #[test]
    fn desktop_menu_empty_space_is_not_a_file() {
        let s = Selection {
            targets: vec![],
            virtual_items: false,
            size: 48,
        };
        let empty = commands(&entries(&s, false));
        assert!(
            empty.contains(&A::Refresh)
                && empty.contains(&A::Display)
                && empty.contains(&A::NewFolder)
        );
        assert!(!empty.contains(&A::Paste) && !empty.contains(&A::Rename));
        assert!(commands(&entries(&s, true)).contains(&A::Paste));
    }

    #[test]
    fn desktop_menu_folder_and_file_have_distinct_actions() {
        let mut s = Selection {
            targets: vec![(r"C:\fake\folder".into(), true)],
            virtual_items: false,
            size: 0,
        };
        let folder = commands(&entries(&s, false));
        assert!(
            folder.contains(&A::Open)
                && folder.contains(&A::Terminal)
                && folder.contains(&A::Rename)
        );
        assert!(!folder.contains(&A::ChooseApp));
        s.targets[0].1 = false;
        let file = commands(&entries(&s, false));
        assert!(
            file.contains(&A::Open) && file.contains(&A::ChooseApp) && file.contains(&A::Reveal)
        );
        assert!(!file.contains(&A::Terminal) && !file.contains(&A::NewFolder));
    }

    #[test]
    fn desktop_menu_mixed_and_virtual_selections_are_safe() {
        let mut s = Selection {
            targets: vec![(r"C:\user\a".into(), false), (r"C:\public\b".into(), true)],
            virtual_items: false,
            size: 0,
        };
        let many = commands(&entries(&s, false));
        assert!(many.contains(&A::Copy) && many.contains(&A::More));
        assert!(
            !many.contains(&A::Reveal) && !many.contains(&A::Rename) && !many.contains(&A::Open)
        );
        s.targets.clear();
        s.virtual_items = true;
        let special = commands(&entries(&s, false));
        assert!(special.contains(&A::More));
        s.targets.push(("::{test}".into(), false));
        let virtual_item = commands(&entries(&s, false));
        assert!(
            virtual_item.contains(&A::VirtualOpen) && virtual_item.contains(&A::VirtualProperties)
        );
        assert!(!virtual_item.contains(&A::Cut) && !virtual_item.contains(&A::Rename));
        assert!(
            !special.contains(&A::NewFolder)
                && !special.contains(&A::Paste)
                && !special.contains(&A::Copy)
        );
    }
}
