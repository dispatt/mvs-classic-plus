//! The updater's pages: Windows' task dialogs, one that asks and one that shows a job's progress.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOG_FLAGS, TASKDIALOG_MESSAGES, TASKDIALOG_NOTIFICATIONS, TASKDIALOGCONFIG,
    TASKDIALOGCONFIG_0, TDCBF_CANCEL_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_CALLBACK_TIMER, TDF_CAN_BE_MINIMIZED,
    TDF_SHOW_PROGRESS_BAR, TDM_CLICK_BUTTON, TDM_ENABLE_BUTTON, TDM_SET_MARQUEE_PROGRESS_BAR,
    TDM_SET_PROGRESS_BAR_MARQUEE, TDM_SET_PROGRESS_BAR_POS, TDN_BUTTON_CLICKED, TDN_CREATED, TDN_TIMER,
    TaskDialogIndirect,
};
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, SendMessageW};
use windows::core::{HRESULT, HSTRING, PCWSTR};

const TITLE: &str = "MVSC Updater";
/// The program's icon (mvs-app's build.rs ICON_GROUP), as a resource's name.
const ICON: PCWSTR = PCWSTR(std::ptr::without_provenance(1));
/// The first button's id; the others follow it.
const FIRST: i32 = 100;

/// A page's common part.
fn config(title: &HSTRING, head: &HSTRING, text: &HSTRING, flags: TASKDIALOG_FLAGS) -> TASKDIALOGCONFIG {
    // SAFETY: this program's own module.
    let module = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: module.into(),
        dwFlags: flags,
        pszWindowTitle: PCWSTR(title.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: ICON },
        pszMainInstruction: PCWSTR(head.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        ..Default::default()
    }
}

/// Shows a page with `buttons`, the first the default: which was pressed, None when the page was closed.
pub fn ask(head: &str, text: &str, buttons: &[&str]) -> Option<usize> {
    let (title, head, text) = (HSTRING::from(TITLE), HSTRING::from(head), HSTRING::from(text));
    let names: Vec<HSTRING> = buttons.iter().map(|b| HSTRING::from(*b)).collect();
    let list: Vec<TASKDIALOG_BUTTON> = (FIRST..)
        .zip(&names)
        .map(|(id, n)| TASKDIALOG_BUTTON { nButtonID: id, pszButtonText: PCWSTR(n.as_ptr()) })
        .collect();
    let mut c = config(&title, &head, &text, TDF_ALLOW_DIALOG_CANCELLATION);
    c.cButtons = list.len() as u32;
    c.pButtons = list.as_ptr();
    c.nDefaultButton = FIRST;
    let mut pressed = 0;
    // SAFETY: the strings and the buttons outlive the call.
    if let Err(e) = unsafe { TaskDialogIndirect(&c, Some(&mut pressed), None, None) } {
        eprintln!("mvs-updater: no window: {e}");
        return None;
    }
    usize::try_from(pressed - FIRST).ok().filter(|k| *k < buttons.len())
}

/// A job's progress, in whole percent; none told yet: the bar only moves.
#[derive(Clone)]
pub struct Progress(Arc<AtomicU32>);

const UNTOLD: u32 = u32::MAX;

impl Progress {
    pub fn set(&self, percent: u32) {
        self.0.store(percent, Ordering::Relaxed);
    }
}

/// What the progress page's callback reads.
struct Job<T> {
    progress: Progress,
    shown: u32,
    rx: Receiver<T>,
    result: Option<T>,
    /// The page closed on its own: the job ended.
    ended: bool,
    may_cancel: bool,
}

/// Runs `work` on a thread of its own behind a page with a progress bar. None when the player cancelled (only with
/// `may_cancel`; the thread goes on, so the program ends next) or the job died.
pub fn busy<T: Send + 'static>(
    head: &str,
    text: &str,
    may_cancel: bool,
    work: impl FnOnce(&Progress) -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = channel();
    let progress = Progress(Arc::new(AtomicU32::new(UNTOLD)));
    let told = progress.clone();
    std::thread::Builder::new().name("updater".into()).spawn(move || drop(tx.send(work(&told)))).ok()?;
    let mut job = Job { progress, shown: UNTOLD, rx, result: None, ended: false, may_cancel };
    let (title, head, text) = (HSTRING::from(TITLE), HSTRING::from(head), HSTRING::from(text));
    let mut c = config(&title, &head, &text, TDF_CALLBACK_TIMER | TDF_SHOW_PROGRESS_BAR | TDF_CAN_BE_MINIMIZED);
    c.dwCommonButtons = TDCBF_CANCEL_BUTTON;
    c.pfCallback = Some(on_page::<T>);
    c.lpCallbackData = (&raw mut job) as isize;
    // SAFETY: the strings and the job outlive the call, whose callback runs on this thread.
    let shown = unsafe { TaskDialogIndirect(&c, None, None, None) };
    if let Err(e) = shown {
        // (no page: the job is waited for all the same)
        eprintln!("mvs-updater: no window: {e}");
        return job.rx.recv().ok();
    }
    job.result
}

/// The progress page's callback: the bar moved, and the page closed once the job has ended.
unsafe extern "system" fn on_page<T>(
    page: HWND,
    msg: TASKDIALOG_NOTIFICATIONS,
    w: WPARAM,
    _: LPARAM,
    data: isize,
) -> HRESULT {
    // SAFETY: `busy`'s job, which outlives the page; the page calls on the thread that owns it. No borrow is held over
    // a message sent to the page, which calls back here before it returns.
    let job = data as *mut Job<T>;
    let send = |m: TASKDIALOG_MESSAGES, w: usize, l: isize| unsafe {
        SendMessageW(page, m.0 as u32, Some(WPARAM(w)), Some(LPARAM(l)));
    };
    match msg {
        TDN_CREATED => {
            send(TDM_SET_MARQUEE_PROGRESS_BAR, 1, 0);
            send(TDM_SET_PROGRESS_BAR_MARQUEE, 1, 0);
            if !unsafe { (*job).may_cancel } {
                send(TDM_ENABLE_BUTTON, IDCANCEL.0 as usize, 0);
            }
        }
        TDN_TIMER => {
            let (now, was) = unsafe { ((*job).progress.0.load(Ordering::Relaxed), (*job).shown) };
            if now != was {
                unsafe { (*job).shown = now };
                if was == UNTOLD {
                    send(TDM_SET_PROGRESS_BAR_MARQUEE, 0, 0);
                    send(TDM_SET_MARQUEE_PROGRESS_BAR, 0, 0);
                }
                send(TDM_SET_PROGRESS_BAR_POS, now as usize, 0);
            }
            let end = match unsafe { (*job).rx.try_recv() } {
                Ok(r) => {
                    unsafe { (*job).result = Some(r) };
                    true
                }
                Err(TryRecvError::Disconnected) => true,
                Err(TryRecvError::Empty) => false,
            };
            if end && !unsafe { (*job).ended } {
                unsafe { (*job).ended = true };
                send(TDM_ENABLE_BUTTON, IDCANCEL.0 as usize, 1);
                send(TDM_CLICK_BUTTON, IDCANCEL.0 as usize, 0);
            }
        }
        TDN_BUTTON_CLICKED if w.0 == IDCANCEL.0 as usize && !unsafe { (*job).ended || (*job).may_cancel } => {
            return S_FALSE;
        }
        _ => {}
    }
    S_OK
}
