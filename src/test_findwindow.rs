fn main() {
    unsafe {
        let hwnd = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
            windows::core::w!("Progman"),
            None,
        );
        println!("FindWindowW(Progman) = {:?}", hwnd);
    }
}
