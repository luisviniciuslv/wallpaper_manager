use windows::Win32::UI::WindowsAndMessaging::GetShellWindow;

fn main() {
    unsafe {
        let hwnd = GetShellWindow();
        println!("GetShellWindow: {:?}", hwnd);
    }
}
