//! Private download transfer and progress checks.

use std::fs;

use gamemanager_core::OperationProgress;

use crate::download::{download_with_progress, transfer};

#[test]
fn download_transfer_reports_actual_progress_and_enforces_the_limit() {
    let body = vec![7_u8; 300 * 1024];
    let mut output = Vec::new();
    let mut events = Vec::new();
    transfer(
        &mut body.as_slice(),
        &mut output,
        1024 * 1024,
        Some(body.len() as u64),
        "NW.js",
        &mut |progress| events.push(progress),
    )
    .unwrap();
    assert_eq!(output, body);
    assert!(events.len() >= 2);
    match events.first() {
        Some(OperationProgress::Downloading {
            artifact,
            downloaded,
            total,
        }) => {
            assert_eq!(*artifact, "NW.js");
            assert_eq!(*downloaded, 0);
            assert_eq!(*total, Some(body.len() as u64));
        }
        other => panic!("unexpected first event: {other:?}"),
    }
    match events.last() {
        Some(OperationProgress::Downloading {
            artifact,
            downloaded,
            total,
        }) => {
            assert_eq!(*artifact, "NW.js");
            assert_eq!(*downloaded, body.len() as u64);
            assert_eq!(*total, Some(body.len() as u64));
        }
        other => panic!("unexpected final event: {other:?}"),
    }

    let mut output = Vec::new();
    let mut events = Vec::new();
    let error = transfer(
        &mut body.as_slice(),
        &mut output,
        1024,
        Some(body.len() as u64),
        "UMU",
        &mut |progress| events.push(progress),
    )
    .unwrap_err();
    assert!(error.to_string().contains("size limit"), "{error}");
    assert!(output.len() <= 1024);
    assert!(events.iter().all(|event| match event {
        OperationProgress::Downloading { downloaded, .. } => *downloaded <= 1024,
        OperationProgress::Working { .. } => true,
    }));
}

#[test]
fn http_download_reports_content_length_and_completion() {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let body = vec![b'x'; 4096];
    let served = body.clone();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0_u8; 1024];
        let _ = stream.read(&mut request);
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            served.len()
        )
        .unwrap();
        stream.write_all(&served).unwrap();
    });

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("artifact");
    let mut events = Vec::new();
    download_with_progress(
        &format!("http://{address}/artifact"),
        &path,
        8192,
        "UMU",
        &mut |progress| events.push(progress),
    )
    .unwrap();
    server.join().unwrap();

    assert_eq!(fs::read(&path).unwrap(), body);
    let downloaded = events
        .iter()
        .filter_map(|event| match event {
            OperationProgress::Downloading {
                downloaded, total, ..
            } => Some((*downloaded, *total)),
            OperationProgress::Working { .. } => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(downloaded.first(), Some(&(0, Some(body.len() as u64))));
    assert_eq!(
        downloaded.last(),
        Some(&(body.len() as u64, Some(body.len() as u64)))
    );
}
