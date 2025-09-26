use libc::{epoll_create1, epoll_ctl, epoll_wait, EPOLLIN, EPOLLHUP, EPOLLERR, EPOLL_CTL_ADD, epoll_event};
use std::net::TcpListener;
use std::os::unix::io::AsRawFd;

fn main() {
    let listener = TcpListener::bind("127.0.0.1:8080").unwrap();
    listener.set_nonblocking(true).unwrap();

    let epoll_fd = unsafe { epoll_create1(0) };
    if epoll_fd < 0 { panic!("Impossible de créer epoll"); }

    let mut event = epoll_event { events: EPOLLIN as u32, u64: listener.as_raw_fd() as u64 };
    unsafe { epoll_ctl(epoll_fd, EPOLL_CTL_ADD, listener.as_raw_fd(), &mut event); }

    let mut events = vec![epoll_event { events: 0, u64: 0 }; 1024];

    println!("Serveur en écoute sur http://127.0.0.1:8080");

    loop {
        let nfds = unsafe { epoll_wait(epoll_fd, events.as_mut_ptr(), events.len() as i32, -1) };
        if nfds < 0 { continue; }

        for i in 0..nfds as usize {
            let fd = events[i].u64 as i32;
            let ev = events[i].events;

            if fd == listener.as_raw_fd() {
                // Nouvelle connexion
                loop {
                    match listener.accept() {
                        Ok((stream, addr)) => {
                            println!("Nouvelle connexion: {}", addr);
                            let fd_client = stream.as_raw_fd();
                            unsafe {
                                let mut ev_client = epoll_event {
                                    events: EPOLLIN as u32 | EPOLLHUP as u32 | EPOLLERR as u32,
                                    u64: fd_client as u64,
                                };
                                epoll_ctl(epoll_fd, EPOLL_CTL_ADD, fd_client, &mut ev_client);
                            }
                            // Ne pas fermer stream ici
                            std::mem::forget(stream);
                        }
                        Err(_) => break, // plus de connexion à accepter
                    }
                }
            } else {
                if (ev as i32) & (EPOLLHUP | EPOLLERR) != 0 {
                    unsafe { libc::close(fd); }
                    continue;
                }

                let mut buffer = [0u8; 512];
                let n = unsafe { libc::read(fd, buffer.as_mut_ptr() as *mut _, buffer.len()) };
                if n > 0 {
                    let n = n as usize;
                    let request = String::from_utf8_lossy(&buffer[..n]);
                    println!("Requête reçue :\n{}", request);

                    let body = b"Hello world";
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n",
                        body.len()
                    );

                    // write header
                    let header_bytes = response.as_bytes();
                    let mut written = 0;
                    while written < header_bytes.len() {
                        let w = unsafe {
                            libc::write(fd, header_bytes[written..].as_ptr() as *const _, header_bytes.len() - written)
                        };
                        if w <= 0 { break; }
                        written += w as usize;
                    }

                    // write body
                    written = 0;
                    while written < body.len() {
                        let w = unsafe { libc::write(fd, body[written..].as_ptr() as *const _, body.len() - written) };
                        if w <= 0 { break; }
                        written += w as usize;
                    }

                    unsafe { libc::close(fd); } // fermer après tout
                } else {
                    unsafe { libc::close(fd); }
                }
            }
        }
    }
}
