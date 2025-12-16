use std::env;
use std::io::{self, Write, Read};
use std::net::{IpAddr,TcpStream, SocketAddr};
use std::str::FromStr;
use std::process;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

const MAX: u16 = 65535;

#[derive(Clone)]
struct PortInfo {
    port: u16,
    protocol: String,
}

struct Arguments {
    #[allow(dead_code)]
    flag : String,
    ipaddr: IpAddr,
    threads: u16,
}
impl Arguments {
    fn new(args: &[String]) -> Result<Arguments, &'static str> {
        if args.len() < 2{
            return Err("not enough arguments");
        } else if args.len() > 4 {
            return Err("too many arguments");
        }
        let f = args[1].clone();
        if let Ok(ipaddr) = IpAddr::from_str(&f){
            return Ok(Arguments{flag: String::from(""), ipaddr, threads: 4})
        }else {
            let flag = args[1].clone();
            if flag.contains("-h") || flag.contains("-help") && args.len() == 2 {
                println!("Usage : -j to select how many threads you want \
                \r\n      -h or -help to show this help message");
                return Err("help");
            } else if flag.contains("-h") || flag.contains("-help"){
                return Err("Too many Arguments");
            } else if flag.contains("-j"){
                let ipaddr = match IpAddr::from_str(&args[3]){
                    Ok(s) => s,
                    Err(_) => return Err("Invalid IP address")
                };
                let threads = match args[2].parse::<u16>(){
                    Ok(s) => s,
                    Err(_) => return Err("Failure parsing")
                };
                return Ok(Arguments{threads, flag, ipaddr});
            } else {
                return Err("Invalid Syntax");
            }
        }
    }
}

fn detect_protocol(addr: IpAddr, port: u16) -> String {
    let socket_addr = SocketAddr::new(addr, port);
    let timeout = Duration::from_secs(2);
    
    if let Ok(mut stream) = TcpStream::connect_timeout(&socket_addr, timeout) {
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
        stream.set_write_timeout(Some(Duration::from_secs(2))).ok();
        
        let mut buffer = vec![0u8; 1024];
        
        if let Ok(bytes_read) = stream.read(&mut buffer) {
            if bytes_read > 0 {
                let response = String::from_utf8_lossy(&buffer[..bytes_read]);
                
                if response.starts_with("SSH-") {
                    return "SSH".to_string();
                } else if response.starts_with("220") && response.contains("FTP") {
                    return "FTP".to_string();
                } else if response.starts_with("220") && (response.contains("SMTP") || response.contains("mail")) {
                    return "SMTP".to_string();
                } else if response.starts_with("+OK") {
                    return "POP3".to_string();
                } else if response.starts_with("* OK") {
                    return "IMAP".to_string();
                }
            }
        }
        
        if let Ok(mut stream) = TcpStream::connect_timeout(&socket_addr, timeout) {
            stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
            stream.set_write_timeout(Some(Duration::from_secs(2))).ok();
            
            let http_request = b"GET / HTTP/1.0\r\n\r\n";
            if stream.write_all(http_request).is_ok() {
                let mut buffer = vec![0u8; 1024];
                if let Ok(bytes_read) = stream.read(&mut buffer) {
                    if bytes_read > 0 {
                        let response = String::from_utf8_lossy(&buffer[..bytes_read]);
                        if response.starts_with("HTTP/") {
                            return "HTTP".to_string();
                        } else if response.contains("html") || response.contains("HTML") {
                            return "HTTP".to_string();
                        }
                    }
                }
            }
        }
        
        if let Ok(mut stream) = TcpStream::connect_timeout(&socket_addr, timeout) {
            stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
            stream.set_write_timeout(Some(Duration::from_secs(2))).ok();
            
            let redis_ping = b"*1\r\n$4\r\nPING\r\n";
            if stream.write_all(redis_ping).is_ok() {
                let mut buffer = vec![0u8; 256];
                if let Ok(bytes_read) = stream.read(&mut buffer) {
                    if bytes_read > 0 {
                        let response = String::from_utf8_lossy(&buffer[..bytes_read]);
                        if response.contains("PONG") || response.starts_with("+PONG") {
                            return "Redis".to_string();
                        }
                    }
                }
            }
        }
    }
    
    match port {
        21 => "FTP".to_string(),
        22 => "SSH".to_string(),
        23 => "Telnet".to_string(),
        25 => "SMTP".to_string(),
        53 => "DNS".to_string(),
        80 => "HTTP".to_string(),
        110 => "POP3".to_string(),
        143 => "IMAP".to_string(),
        443 => "HTTPS".to_string(),
        445 => "SMB".to_string(),
        587 => "SMTP".to_string(),
        993 => "IMAPS".to_string(),
        995 => "POP3S".to_string(),
        1433 => "MSSQL".to_string(),
        3306 => "MySQL".to_string(),
        3389 => "RDP".to_string(),
        5432 => "PostgreSQL".to_string(),
        5900 => "VNC".to_string(),
        6379 => "Redis".to_string(),
        8080 => "HTTP".to_string(),
        8443 => "HTTPS".to_string(),
        27017 => "MongoDB".to_string(),
        _ => "Unknown".to_string(),
    }
}

fn scan(tx: Sender<PortInfo>, start_port: u16, addr: IpAddr, num_threads: u16){
    let mut port : u16 = start_port + 1 ;
    loop {
        match TcpStream::connect((addr,port)){
            Ok(_) => {
                print!(".");
                io::stdout().flush().unwrap();
                let protocol = detect_protocol(addr, port);
                let port_info = PortInfo { port, protocol };
                tx.send(port_info).unwrap();
            }
            Err(_) => {}
        }
        if (MAX - port) <= num_threads{
            break;
        }
        port += num_threads;
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let program = args[0].clone();
    let arguments = Arguments::new(&args).unwrap_or_else(
        |err|{
            if err.contains("help"){
                process::exit(0);
            }else {
                eprintln!("{} problem parsing arguments: {}", program, err);
                process::exit(1);
            }
        }
    );
    let num_threads = arguments.threads;
    let addr = arguments.ipaddr;
    let (tx,rx) = channel();
    for i in 0..num_threads{
        let tx = tx.clone();

        thread::spawn(move || { scan(tx, i, addr, num_threads);});
    }

    let mut out = vec![];
    drop(tx);
    for p in rx{
        out.push(p);
    }
    println!();
    out.sort_by_key(|info| info.port);
    for v in out {
        println!("{} is open (Protocol: {})", v.port, v.protocol);
    }
}
