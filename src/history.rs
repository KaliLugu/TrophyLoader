//! Les pages déjà vues, pour les boutons « précédent » et « suivant » de la souris.

pub struct History<P> {
    back: Vec<P>,
    forward: Vec<P>,
}

impl<P> Default for History<P> {
    fn default() -> Self {
        Self { back: Vec::new(), forward: Vec::new() }
    }
}

impl<P: PartialEq> History<P> {
    /// On est passé de `from` à une nouvelle page.
    pub fn visit(&mut self, from: P) {
        self.back.push(from);
        self.forward.clear();
    }

    /// On est remonté de `from` à sa page parente `to`. Si on en venait, c'est un retour en
    /// arrière : sinon « précédent » rouvrirait la page qu'on vient de quitter.
    pub fn up(&mut self, from: P, to: &P) {
        if self.back.last() == Some(to) {
            self.back.pop();
            self.forward.push(from);
        } else {
            self.visit(from);
        }
    }

    /// La page où aller depuis `current`, en sautant celles qui n'existent plus.
    pub fn step(&mut self, forward: bool, current: P, exists: impl Fn(&P) -> bool) -> Option<P> {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        while let Some(place) = from.pop() {
            if place != current && exists(&place) {
                to.push(current);
                return Some(place);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn any(_: &char) -> bool {
        true
    }

    #[test]
    fn goes_back_then_forward() {
        let mut history = History::default();
        history.visit('a');
        history.visit('b');
        assert_eq!(history.step(false, 'c', any), Some('b'));
        assert_eq!(history.step(false, 'b', any), Some('a'));
        assert_eq!(history.step(false, 'a', any), None);
        assert_eq!(history.step(true, 'a', any), Some('b'));
        // Une nouvelle page efface la suite.
        history.visit('b');
        assert_eq!(history.step(true, 'd', any), None);
        assert_eq!(history.step(false, 'd', any), Some('b'));
    }

    #[test]
    fn up_is_a_step_back_when_coming_from_the_parent() {
        let mut history = History::default();
        history.visit('a');
        history.up('b', &'a');
        assert_eq!(history.step(false, 'a', any), None);
        assert_eq!(history.step(true, 'a', any), Some('b'));

        let mut history = History::default();
        history.visit('x');
        history.up('b', &'a');
        assert_eq!(history.step(false, 'a', any), Some('b'));
    }

    #[test]
    fn skips_pages_that_are_gone() {
        let mut history = History::default();
        for place in ['x', 'a', 'b'] {
            history.visit(place);
        }
        // `b` a disparu, et `a` est la page affichée.
        assert_eq!(history.step(false, 'a', |place| *place != 'b'), Some('x'));
    }
}
