use super::*;
use std::cell::Cell;

struct TestNotifier {
    calls: Cell<usize>,
    should_fail: bool,
}

impl AudioNotifier for TestNotifier {
    fn notify_completion(&self) -> io::Result<()> {
        self.calls.set(self.calls.get() + 1);
        if self.should_fail {
            Err(io::Error::other("test output failure"))
        } else {
            Ok(())
        }
    }
}

#[test]
fn notifies_once_when_sound_is_enabled() {
    let notifier = TestNotifier {
        calls: Cell::new(0),
        should_fail: false,
    };

    assert!(notify_session_completion(Settings::default(), &notifier).unwrap());
    assert_eq!(notifier.calls.get(), 1);
}

#[test]
fn skips_notification_when_sound_is_disabled() {
    let notifier = TestNotifier {
        calls: Cell::new(0),
        should_fail: false,
    };
    let settings = Settings::new(25, 5, 15, 4, false).unwrap();

    assert!(!notify_session_completion(settings, &notifier).unwrap());
    assert_eq!(notifier.calls.get(), 0);
}

#[test]
fn reports_notification_output_failures() {
    let notifier = TestNotifier {
        calls: Cell::new(0),
        should_fail: true,
    };

    assert!(notify_session_completion(Settings::default(), &notifier).is_err());
}
