//! Messages that Boughs types in the terminal of a session, without mixing them
//! with what the user is typing there.

use crate::domain::session::SessionId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    pub text: String,
    /// Not worth sending after this session gets the answer to this request.
    pub request: Option<(SessionId, usize)>,
}

/// What a session has to receive, in order.
#[derive(Debug, Default)]
pub struct Mailbox {
    waiting: Vec<Mail>,
    typed: Option<Typed>,
    /// On their way here, still to be written.
    coming: usize,
}

/// In the terminal, but Claude Code did not take it yet.
#[derive(Debug)]
struct Typed {
    mails: usize,
    /// How many prompts Claude Code had taken before.
    prompts: usize,
}

impl Mailbox {
    pub fn add(&mut self, mail: Mail) {
        self.waiting.push(mail);
    }

    /// Another one will be added, or not, and then `arrived` is called.
    pub fn expect(&mut self) {
        self.coming += 1;
    }

    pub fn arrived(&mut self) {
        self.coming = self.coming.saturating_sub(1);
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty() && self.coming == 0
    }

    /// Drops the ones about requests that are no longer `open`.
    pub fn drop_answered(&mut self, open: impl Fn(SessionId, usize) -> bool) {
        if self.typed.is_none() {
            self.waiting
                .retain(|mail| mail.request.is_none_or(|(id, number)| open(id, number)));
        }
    }

    /// Everything that waits, to type at once. `None` if there is nothing or if
    /// Claude Code still has to take the last one.
    pub fn next(&mut self, prompts: usize) -> Option<String> {
        if self.typed.is_some() || self.waiting.is_empty() {
            return None;
        }
        let mails = self.waiting.len();
        self.typed = Some(Typed { mails, prompts });
        let texts: Vec<_> = self.waiting.iter().map(|mail| &*mail.text).collect();
        Some(texts.join("\n\n"))
    }

    /// Claude Code has taken this many prompts.
    pub fn taken(&mut self, prompts: usize) {
        if let Some(typed) = self.typed.take_if(|typed| prompts > typed.prompts) {
            self.waiting.drain(..typed.mails);
        }
    }

    /// Claude Code did not take what was typed when it had taken this many
    /// prompts. Returns whether it goes back to waiting.
    pub fn give_up(&mut self, prompts: usize) -> bool {
        self.typed
            .take_if(|typed| typed.prompts == prompts)
            .is_some()
    }
}

/// A text from the history, which cannot be counted.
const UNKNOWN: usize = usize::MAX / 2;

/// What the user may have left in the input of Claude Code. An Enter from
/// Boughs would send it too.
#[derive(Debug, Default)]
pub struct Draft {
    letters: usize,
    /// It went somewhere, and Claude Code did not say where yet.
    sent: bool,
}

impl Draft {
    /// For when nobody knows what is on the screen, such as a conversation that
    /// was just resumed.
    pub fn unknown() -> Self {
        Self {
            letters: 0,
            sent: true,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.letters == 0 && !self.sent
    }

    /// The user pressed keys.
    pub fn press(&mut self, data: &[u8]) {
        const PASTE: &[u8] = b"\x1b[200~";
        const FROM_HISTORY: [&[u8]; 4] = [b"\x1b[A", b"\x1b[B", b"\x1bOA", b"\x1bOB"];
        match data {
            b"\r" => *self = Self::unknown(),
            b"\x7f" | b"\x08" => self.letters = self.letters.saturating_sub(1),
            // Ctrl+C and Ctrl+U clear it.
            b"\x03" | b"\x15" => self.letters = 0,
            _ if FROM_HISTORY.contains(&data) => self.letters = UNKNOWN,
            // Claude Code puts an image from the clipboard in the input.
            b"\x16" | b"\x1bv" => self.letters = self.letters.saturating_add(1).min(UNKNOWN),
            // Other keys, and what the terminal answers by itself.
            [b'\x1b', ..] if !data.starts_with(PASTE) => {}
            _ => {
                let text = String::from_utf8_lossy(data);
                let letters = text.chars().filter(|letter| !letter.is_control()).count();
                self.letters = self.letters.saturating_add(letters).min(UNKNOWN);
            }
        }
    }

    /// Claude Code took a prompt or ended a turn, so it has what was sent.
    pub fn settle(&mut self) {
        self.sent = false;
    }

    /// The user interrupted the turn, which may bring the prompt back.
    pub fn bring_back(&mut self) {
        self.sent = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mail(text: &str) -> Mail {
        Mail {
            text: text.into(),
            request: None,
        }
    }

    #[test]
    fn keeps_a_message_until_it_is_taken() {
        let mut mailbox = Mailbox::default();
        mailbox.add(mail("a"));
        mailbox.add(mail("b"));
        assert_eq!(mailbox.next(3).as_deref(), Some("a\n\nb"));
        mailbox.add(mail("c"));
        assert_eq!(mailbox.next(3), None);

        mailbox.taken(3);
        assert!(!mailbox.give_up(2));
        assert!(mailbox.give_up(3));
        assert_eq!(mailbox.next(3).as_deref(), Some("a\n\nb\n\nc"));
        mailbox.add(mail("d"));
        mailbox.taken(4);
        assert!(!mailbox.give_up(3));
        assert_eq!(mailbox.next(4).as_deref(), Some("d"));
        mailbox.taken(5);
        assert!(mailbox.is_empty());
    }

    #[test]
    fn is_not_empty_while_a_message_is_coming() {
        let mut mailbox = Mailbox::default();
        mailbox.expect();
        assert!(!mailbox.is_empty());
        assert_eq!(mailbox.next(0), None);
        mailbox.arrived();
        assert!(mailbox.is_empty());
    }

    #[test]
    fn drops_what_was_answered_before_it_went() {
        let id = SessionId::generate();
        let mut mailbox = Mailbox::default();
        mailbox.add(Mail {
            request: Some((id, 1)),
            ..mail("a")
        });
        mailbox.add(mail("b"));
        mailbox.drop_answered(|_, _| true);
        mailbox.drop_answered(|asked, number| (asked, number) != (id, 1));
        assert_eq!(mailbox.next(0).as_deref(), Some("b"));
    }

    #[test]
    fn knows_when_the_user_left_something_in_the_input() {
        let mut draft = Draft::default();
        let mut after = |keys: &[&str]| {
            keys.iter().for_each(|key| draft.press(key.as_bytes()));
            draft.is_empty()
        };
        // The focus and the position of the cursor are not keys.
        assert!(after(&["\x1b[I", "\x1b[12;40R"]));
        assert!(!after(&["o", "é"]));
        assert!(!after(&["\x7f"]));
        assert!(after(&["\x7f"]));
        assert!(!after(&["\x1b[200~two\nlines\x1b[201~"]));
        assert!(after(&["\x15"]));
        assert!(!after(&["\x1b[A", "\x7f"]));
        assert!(after(&["\x15", "\x1b_Gi=1;OK\x1b\\"]));
        for paste_image in ["\x16", "\x1bv"] {
            assert!(!after(&[paste_image]));
            assert!(after(&["\x7f"]));
        }

        // It may have been a command, which opens a menu.
        draft.press(b"\r");
        assert!(!draft.is_empty());
        draft.settle();
        assert!(draft.is_empty());
        draft.press(b"a");
        draft.settle();
        assert!(!draft.is_empty());
    }
}
