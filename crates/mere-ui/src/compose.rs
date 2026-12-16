
use mere_app::Ime;
use mere_log::observe;

use crate::edit::Outcome;
use crate::field::FieldState;

pub(crate) struct Compose {
    pub text: String,
    pub cursor: usize,
}

impl Compose {
    pub fn shown(&self) -> bool {
        !self.text.is_empty()
    }
}

pub(crate) fn apply(st: &mut FieldState, ime: &Ime, max_chars: usize) -> Outcome {
    match ime {
        Ime::Start => {
            st.compose = Some(Compose { text: String::new(), cursor: 0 });
            observe!(Debug, "ime: composition starts");
            Outcome::None
        }
        Ime::Update { text, cursor } => {
            let n = text.chars().count();
            let cursor = (*cursor).min(n);
            st.compose = Some(Compose { text: text.clone(), cursor });
            observe!(Debug, "ime: composition of {n} chars, caret {cursor}");
            Outcome::None
        }
        Ime::Commit { text } => {
            st.compose = None;
            let changed = st.edit.commit(text, max_chars);
            observe!(Debug, "ime: commit of {} chars, changed {changed}", text.chars().count());
            if changed { Outcome::Edited } else { Outcome::None }
        }
        Ime::End => {
            st.compose = None;
            observe!(Debug, "ime: composition ends");
            Outcome::None
        }
    }
}
