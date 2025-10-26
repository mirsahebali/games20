/// Support both sync and async tasks in bevy
pub mod multi_assets {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    };

    use bevy::prelude::*;
    use event_listener::Event;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, States, Default)]
    pub enum LoadingState {
        #[default]
        Loading,
        Loaded,
    }

    /// For sync only,
    /// easiest implementation is [`Arc<()>`] and use [`Arc::strong_count`] for completion
    /// [`Arc<Atomic>`] is a more robust solution
    #[derive(Debug, Resource, Deref)]
    pub struct AssetBarrier(pub Arc<AssetBarrierInner>);

    /// This guard is acquired by [`AssetServer::load_acquire`]
    /// and dropped once finished
    #[derive(Debug, Deref)]
    pub struct AssetBarrierGuard(pub Arc<AssetBarrierInner>);

    /// Tracks how many guard are remaining
    #[derive(Debug, Resource)]
    pub struct AssetBarrierInner {
        pub count: AtomicU32,

        /// this can be ommitted if the async is not needed
        pub notify: Event,
    }

    /// State of loading asynchronously
    #[derive(Debug, Resource)]
    pub struct AsyncLoadingState(pub Arc<AtomicBool>);

    /// Entities that are to be removed once loaded finished
    #[derive(Debug, Component)]
    pub struct Loading;

    /// Marker for 'loading...' text component
    #[derive(Debug, Component)]
    pub struct LoadingText;

    impl AssetBarrier {
        /// Create an [`AssetBarrier`] with an [`AssetBarrierGuard`]
        pub fn new() -> (AssetBarrier, AssetBarrierGuard) {
            let inner = Arc::new(AssetBarrierInner {
                count: AtomicU32::new(1),
                notify: Event::new(),
            });

            (AssetBarrier(inner.clone()), AssetBarrierGuard(inner))
        }

        /// Returns true if all [`AssetBarrierGuard`] is dropped
        pub fn is_ready(&self) -> bool {
            self.count.load(Ordering::Acquire) == 0
        }

        /// Wait for all [`AssetBarrierGuard`] to be dropped asynchronously
        pub fn wait_async(&self) -> impl Future<Output = ()> + 'static {
            let shared = self.0.clone();

            async move {
                loop {
                    // Acquire and event listener
                    let listener = shared.notify.listen();

                    // If all barriers are dropped, return
                    if shared.count.load(Ordering::Acquire) == 0 {
                        return;
                    }

                    // wait for those guard to notify us
                    listener.await;
                }
            }
        }
    }

    impl Clone for AssetBarrierGuard {
        fn clone(&self) -> Self {
            self.count.fetch_add(1, Ordering::AcqRel);
            AssetBarrierGuard(self.0.clone())
        }
    }

    impl Drop for AssetBarrierGuard {
        fn drop(&mut self) {
            let prev = self.count.fetch_sub(1, Ordering::AcqRel);
            if prev == 1 {
                // notify all listeners if reaches 0
                self.notify.notify(usize::MAX);
            }
        }
    }
}
