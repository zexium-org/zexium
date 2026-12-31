//! 開いているプロジェクトの並び。常に 1 件以上。

use crate::Project;

pub struct Projects {
    head: Project,
    tail: Vec<Project>,
}

impl Projects {
    pub(crate) const fn new(first: Project) -> Self {
        Self {
            head: first,
            tail: Vec::new(),
        }
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.tail.len() + 1
    }

    /// 1 件以上あるため常に偽。
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }

    pub fn iter(&self) -> impl Iterator<Item = &Project> {
        std::iter::once(&self.head).chain(&self.tail)
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Project> {
        std::iter::once(&mut self.head).chain(&mut self.tail)
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<&Project> {
        self.iter().nth(index)
    }

    /// `index` のプロジェクト。範囲外は先頭。
    #[must_use]
    pub fn at(&self, index: usize) -> &Project {
        index
            .checked_sub(1)
            .and_then(|rest| self.tail.get(rest))
            .unwrap_or(&self.head)
    }

    pub(crate) fn at_mut(&mut self, index: usize) -> &mut Project {
        index
            .checked_sub(1)
            .and_then(|rest| self.tail.get_mut(rest))
            .unwrap_or(&mut self.head)
    }

    pub(crate) fn push(&mut self, project: Project) {
        self.tail.push(project);
    }

    /// `index` を閉じる。最後の 1 件と範囲外は残す。
    pub(crate) fn remove(&mut self, index: usize) -> Option<Project> {
        if let Some(rest) = index.checked_sub(1) {
            return (rest < self.tail.len()).then(|| self.tail.remove(rest));
        }
        if self.tail.is_empty() {
            return None;
        }
        let next = self.tail.remove(0);
        Some(std::mem::replace(&mut self.head, next))
    }
}

impl<'a> IntoIterator for &'a Projects {
    type Item = &'a Project;
    type IntoIter = std::iter::Chain<std::iter::Once<&'a Project>, std::slice::Iter<'a, Project>>;

    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(&self.head).chain(&self.tail)
    }
}
