//! DD-234: the desktop side of messenger reviews. While a candidate waits, one short-lived thread
//! announces it and reads the replies; otherwise the look at the run costs no network.
use super::*;
use crate::messenger::review::{Desk, tick};

#[derive(Default)]
pub(super) struct Reviews {
    busy: Arc<AtomicBool>,
    next_poll: AtomicU64,
}

impl Startup {
    pub(super) fn review_tick(&self, saved: &Saved) {
        let settings = saved.config.messenger.clone();
        let (now, reviews) = (seconds(), &self.talk.review);
        if !(settings.enabled && settings.reviews) || now < reviews.next_poll.load(Ordering::SeqCst)
        {
            return;
        }
        let Ok(Some(run)) = self.active_run_for(saved) else {
            return;
        };
        if reviews.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        reviews
            .next_poll
            .store(now + talk::review_interval(), Ordering::SeqCst);
        let (root, exe) = (self.broker.dir.clone(), self.broker.exe.clone());
        let (name, goal) = (saved.config.name.clone(), saved.config.goal.clone());
        let busy = reviews.busy.clone();
        std::thread::spawn(move || {
            let desk = Desk {
                root: &root,
                settings: &settings,
                name: &name,
                goal: &goal,
                exe: &exe,
            };
            if let Err(e) = tick(&desk, &run, now) {
                talk::log(&root, &format!("review: {e}"));
            }
            busy.store(false, Ordering::SeqCst);
        });
    }
}
