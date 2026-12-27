//! Cross-device clock skew in the delta probe (ADR-045).
//!
//! The `updated_at` stamp is written by the pushing device's own clock
//! (`user_to_json`). The probe therefore must ask "does the stamp differ"
//! and not "is the stamp newer": a device whose clock runs ahead stamps
//! the row past anything the other device will ever write, and a
//! "newer than" probe would answer "unchanged" to every edit from it.

use futures::executor::block_on;

use origa::domain::{Card, PhraseCard};
use origa::traits::UserRepository;
use ulid::Ulid;

use super::sync_merge;
use super::sync_tests::{SpyLocal, SpyRemote, fixture_user};
use crate::repository::sync_meta_store::{InMemorySyncMetaStore, SyncMetaStore};

type MetaStore = InMemorySyncMetaStore;

/// One device of the account: its local store and its sync bookkeeping.
struct Device {
    local: SpyLocal,
    meta: MetaStore,
}

fn card_count(device: &Device) -> usize {
    device
        .local
        .user()
        .expect("local user")
        .knowledge_set()
        .study_cards()
        .len()
}

impl Device {
    fn new(email: &str) -> Self {
        Self {
            local: SpyLocal::with_user(fixture_user(email)),
            meta: MetaStore::default(),
        }
    }

    /// A user action on this device: a new card lands locally and the
    /// meta is marked dirty (what `save()` does in production).
    fn add_card_locally(&self) {
        block_on(async {
            let mut user = self.local.user().expect("local user");
            user.create_card(Card::Phrase(PhraseCard::new(Ulid::new())))
                .expect("create card");
            self.local.save(&user).await.expect("local save");
            let mut meta = self.meta.load().await.expect("meta");
            meta.mark_dirty();
            self.meta.store(&meta).await.expect("meta store");
        });
    }
}

#[test]
fn device_with_a_fast_clock_pulls_the_other_devices_older_change() {
    // Arrange: one account on two devices, one server row.
    let email = "a@example.com";
    let device_a = Device::new(email);
    let device_b = Device::new(email);
    let remote = SpyRemote::new(vec![]);
    let fast = chrono::Duration::minutes(5);

    // Both devices sync at least once: A creates the row, B merges it.
    // Both are clean with the probe fields recorded.
    block_on(sync_merge(&device_a.local, &remote, &device_a.meta)).expect("A first sync");
    block_on(sync_merge(&device_b.local, &remote, &device_b.meta)).expect("B first sync");

    // B adds a card: its push is stamped by its own clock, which
    // runs 5 minutes ahead of A's.
    remote.set_clock_offset(fast);
    device_b.add_card_locally();
    block_on(sync_merge(&device_b.local, &remote, &device_b.meta)).expect("B push");
    remote.set_clock_offset(chrono::Duration::zero());
    let stamp_b = remote.stored_stamp();

    // A adds a card and pushes: the server row now carries A's content
    // under a stamp that sorts BEFORE B's.
    device_a.add_card_locally();
    block_on(sync_merge(&device_a.local, &remote, &device_a.meta)).expect("A push");
    let stamp_a = remote.stored_stamp();
    assert!(
        stamp_a < stamp_b,
        "A's stamp must sort before B's: {stamp_a} vs {stamp_b}"
    );
    assert_eq!(
        card_count(&device_b),
        1,
        "before A's edit reaches it, B holds only its own card"
    );

    // Act: B restarts — one sync on a clean state is one delta probe.
    let saves_before = device_b.local.save_count();
    block_on(sync_merge(&device_b.local, &remote, &device_b.meta)).expect("B restart sync");

    // Assert: the probe answered with A's row and B merged it in.
    assert_eq!(remote.probe_count(), 1, "one probe");
    assert_eq!(
        device_b.local.save_count(),
        saves_before + 1,
        "B must take the merge path, not the probe skip"
    );
    assert_eq!(card_count(&device_b), 2, "B must show A's card");
}

#[test]
fn steady_state_after_a_push_still_skips_by_one_probe() {
    // The inequality probe must not turn the steady state into an alarm
    // loop: after a push the seen stamp is the pushed stamp, so the
    // server row compares equal.
    let email = "a@example.com";
    let device = Device::new(email);
    let remote = SpyRemote::new(vec![]);

    block_on(sync_merge(&device.local, &remote, &device.meta)).expect("create sync");
    let fetches = remote.fetch_count();
    let saves = device.local.save_count();
    block_on(sync_merge(&device.local, &remote, &device.meta)).expect("steady sync");

    assert_eq!(remote.probe_count(), 1, "one probe");
    assert_eq!(remote.fetch_count(), fetches, "no download");
    assert_eq!(device.local.save_count(), saves, "no local write");
}
