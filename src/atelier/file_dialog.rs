//! Non-blocking native file and message dialogs backed by `rfd::AsyncFileDialog` and
//! `rfd::AsyncMessageDialog`.
//!
//! Calling synchronous `rfd` modal dialogs inside an `eframe` / `winit` callback runs a nested
//! AppKit modal event loop (`NSSavePanel::runModal` / `NSAlert::runModal`) on macOS, which can
//! re-enter `winit` and abort with `panic_cannot_unwind`. All UI-triggered dialogs therefore run
//! as futures polled on the main UI thread via [`Atelier::poll_dialogs`], woken by an
//! `egui::Context` waker that requests a repaint when the sheet completes.

use super::Atelier;
use eframe::egui;
use std::{
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
};

type Completion<S> = Box<dyn FnOnce(&mut S, &egui::Context)>;
type PendingFuture<S> = Pin<Box<dyn Future<Output = Completion<S>>>>;

struct EguiWaker(egui::Context);

impl Wake for EguiWaker {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.request_repaint();
    }
}

fn egui_waker(ctx: &egui::Context) -> Waker {
    Waker::from(Arc::new(EguiWaker(ctx.clone())))
}

fn wrap_task<S, T, F, C>(future: F, on_done: C) -> PendingFuture<S>
where
    S: 'static,
    T: 'static,
    F: Future<Output = T> + 'static,
    C: FnOnce(&mut S, &egui::Context, T) + 'static,
{
    Box::pin(async move {
        let result = future.await;
        Box::new(move |state: &mut S, ctx: &egui::Context| {
            on_done(state, ctx, result);
        }) as Completion<S>
    })
}

/// Single-flight slot for an active asynchronous native dialog polled on the UI thread.
pub(super) struct PendingDialogs<S = Atelier> {
    active: Option<PendingFuture<S>>,
    ctx: Option<egui::Context>,
}

impl<S> Default for PendingDialogs<S> {
    fn default() -> Self {
        Self {
            active: None,
            ctx: None,
        }
    }
}

impl<S: 'static> PendingDialogs<S> {
    pub(super) fn with_context(ctx: egui::Context) -> Self {
        Self {
            active: None,
            ctx: Some(ctx),
        }
    }

    /// Whether a native dialog is currently in flight.
    pub(super) fn is_open(&self) -> bool {
        self.active.is_some()
    }

    /// Installs `future` if no dialog is currently open and requests a repaint so the first poll
    /// runs promptly (registering the waker on macOS and starting worker threads on Windows/Linux).
    pub(super) fn spawn_future<T, F, C>(&mut self, future: F, on_done: C) -> bool
    where
        T: 'static,
        F: Future<Output = T> + 'static,
        C: FnOnce(&mut S, &egui::Context, T) + 'static,
    {
        if self.active.is_some() {
            return false;
        }
        self.active = Some(wrap_task(future, on_done));
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
        true
    }

    /// Polls the active dialog future once with an `egui::Context`-backed waker.
    /// Clears the single-flight slot before returning the completion callback so chained dialogs
    /// spawned inside the callback are accepted.
    pub(super) fn poll(&mut self, ctx: &egui::Context) -> Option<Completion<S>> {
        self.ctx = Some(ctx.clone());
        let waker = egui_waker(ctx);
        let mut task_ctx = Context::from_waker(&waker);
        let future = self.active.as_mut()?;
        match future.as_mut().poll(&mut task_ctx) {
            Poll::Ready(completion) => {
                self.active = None;
                Some(completion)
            }
            Poll::Pending => None,
        }
    }
}

impl Atelier {
    /// Drives any active asynchronous file or message dialog on the main UI thread.
    pub(super) fn poll_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(completion) = self.dialogs.poll(ctx) {
            completion(self, ctx);
        }
    }

    pub(super) fn spawn_pick_file(
        &mut self,
        dialog: rfd::AsyncFileDialog,
        on_done: impl FnOnce(&mut Self, &egui::Context, Option<PathBuf>) + 'static,
    ) -> bool {
        if self.dialogs.is_open() {
            return false;
        }
        let fut = dialog.pick_file();
        self.dialogs.spawn_future(
            async move { fut.await.map(|handle| handle.path().to_path_buf()) },
            on_done,
        )
    }

    pub(super) fn spawn_pick_files(
        &mut self,
        dialog: rfd::AsyncFileDialog,
        on_done: impl FnOnce(&mut Self, &egui::Context, Option<Vec<PathBuf>>) + 'static,
    ) -> bool {
        if self.dialogs.is_open() {
            return false;
        }
        let fut = dialog.pick_files();
        self.dialogs.spawn_future(
            async move {
                fut.await.map(|handles| {
                    handles
                        .into_iter()
                        .map(|h| h.path().to_path_buf())
                        .collect()
                })
            },
            on_done,
        )
    }

    pub(super) fn spawn_pick_folder(
        &mut self,
        dialog: rfd::AsyncFileDialog,
        on_done: impl FnOnce(&mut Self, &egui::Context, Option<PathBuf>) + 'static,
    ) -> bool {
        if self.dialogs.is_open() {
            return false;
        }
        let fut = dialog.pick_folder();
        self.dialogs.spawn_future(
            async move { fut.await.map(|handle| handle.path().to_path_buf()) },
            on_done,
        )
    }

    pub(super) fn spawn_save_file(
        &mut self,
        dialog: rfd::AsyncFileDialog,
        on_done: impl FnOnce(&mut Self, &egui::Context, Option<PathBuf>) + 'static,
    ) -> bool {
        if self.dialogs.is_open() {
            return false;
        }
        let fut = dialog.save_file();
        self.dialogs.spawn_future(
            async move { fut.await.map(|handle| handle.path().to_path_buf()) },
            on_done,
        )
    }

    pub(super) fn spawn_message_dialog(
        &mut self,
        dialog: rfd::AsyncMessageDialog,
        on_done: impl FnOnce(&mut Self, &egui::Context, rfd::MessageDialogResult) + 'static,
    ) -> bool {
        if self.dialogs.is_open() {
            return false;
        }
        let fut = dialog.show();
        self.dialogs.spawn_future(fut, on_done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Default)]
    struct TestState {
        dialogs: PendingDialogs<TestState>,
        events: Vec<String>,
    }

    impl TestState {
        fn poll(&mut self, ctx: &egui::Context) {
            if let Some(completion) = self.dialogs.poll(ctx) {
                completion(self, ctx);
            }
        }
    }

    struct ManualState<T> {
        value: Option<T>,
        waker: Option<Waker>,
    }

    struct ManualFuture<T> {
        state: Arc<Mutex<ManualState<T>>>,
    }

    impl<T> Future for ManualFuture<T> {
        type Output = T;

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let mut state = self.state.lock().unwrap();
            if let Some(value) = state.value.take() {
                Poll::Ready(value)
            } else {
                state.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }

    #[test]
    fn single_flight_rejects_second_dialog_while_pending() {
        let ctx = egui::Context::default();
        let mut state = TestState::default();
        assert!(!state.dialogs.is_open());

        let started =
            state
                .dialogs
                .spawn_future(std::future::pending::<Option<PathBuf>>(), |s, _, _| {
                    s.events.push("first".into());
                });
        assert!(started);
        assert!(state.dialogs.is_open());

        let second = state.dialogs.spawn_future(
            std::future::ready(Some(PathBuf::from("ignored"))),
            |s, _, _| {
                s.events.push("second".into());
            },
        );
        assert!(!second);
        assert!(state.dialogs.is_open());

        state.poll(&ctx);
        assert!(state.dialogs.is_open());
        assert!(state.events.is_empty());
    }

    #[test]
    fn ready_future_executes_callback_and_allows_chaining() {
        let ctx = egui::Context::default();
        let mut state = TestState::default();

        let started = state.dialogs.spawn_future(
            std::future::ready(Some(PathBuf::from("first.json"))),
            |s, _, path| {
                assert!(!s.dialogs.is_open());
                s.events.push(format!("first:{}", path.unwrap().display()));
                let chained = s.dialogs.spawn_future(
                    std::future::ready(Some(PathBuf::from("second.json"))),
                    |s, _, path| {
                        s.events.push(format!("second:{}", path.unwrap().display()));
                    },
                );
                assert!(chained);
            },
        );
        assert!(started);

        state.poll(&ctx);
        assert_eq!(state.events, vec!["first:first.json"]);
        assert!(state.dialogs.is_open());

        state.poll(&ctx);
        assert_eq!(state.events, vec!["first:first.json", "second:second.json"]);
        assert!(!state.dialogs.is_open());
    }

    #[test]
    fn waker_requests_repaint_and_resolves_manual_future() {
        let waker_ctx = egui::Context::default();
        let waker_repaints = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&waker_repaints);
        waker_ctx.set_request_repaint_callback(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        let waker = egui_waker(&waker_ctx);
        waker.wake_by_ref();
        assert!(waker_repaints.load(Ordering::SeqCst) >= 1);

        let ctx = egui::Context::default();
        let repaints = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&repaints);
        ctx.set_request_repaint_callback(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        });

        let shared = Arc::new(Mutex::new(ManualState {
            value: None,
            waker: None,
        }));
        let mut state = TestState {
            dialogs: PendingDialogs::with_context(ctx.clone()),
            events: Vec::new(),
        };
        assert!(state.dialogs.spawn_future(
            ManualFuture {
                state: Arc::clone(&shared),
            },
            |s, _, result: Option<PathBuf>| {
                s.events.push(format!("done:{}", result.unwrap().display()));
            },
        ));
        assert!(repaints.load(Ordering::SeqCst) >= 1);

        state.poll(&ctx);
        assert!(state.dialogs.is_open());
        assert!(state.events.is_empty());

        for _ in 0..3 {
            let mut output = ctx.run_ui(Default::default(), |_| {});
            output.textures_delta.clear();
        }
        repaints.store(0, Ordering::SeqCst);
        {
            let mut guard = shared.lock().unwrap();
            guard.value = Some(Some(PathBuf::from("picked.obj")));
            guard
                .waker
                .take()
                .expect("waker should be registered")
                .wake();
        }
        assert!(repaints.load(Ordering::SeqCst) >= 1);

        state.poll(&ctx);
        assert!(!state.dialogs.is_open());
        assert_eq!(state.events, vec!["done:picked.obj"]);
    }
}
