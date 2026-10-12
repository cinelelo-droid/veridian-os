//! Runtime tmpfs program client. Existing packaged RUN/RUNV remain
//! on libveridian's unchanged v1/v3 helpers.
use userland_rt::call_words;
use veridian_shared::spawn_contract as sc;

pub fn run_tmpfs(ep: u64, name: &str, bare: bool, argv: &[&[u8]], envp: &[&[u8]]) -> u64 {
    let malformed = || sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    if name.is_empty()
        || name.len() > sc::SPAWN_MAX_NAME_BYTES
        || (!bare
            && (argv.is_empty()
                || argv.len() > sc::SPAWN_ARGV_MAX
                || envp.len() > sc::SPAWN_ENVP_MAX))
    {
        return malformed();
    }
    for (i, entry) in argv.iter().chain(envp.iter()).enumerate().filter(|_| !bare) {
        let mut field = [0; sc::SPAWN_ARG_FIELD_WORDS];
        if !sc::spawn_entry_pack(entry, &mut field)
            || (i >= argv.len()
                && !entry
                    .iter()
                    .position(|&b| b == b'=')
                    .is_some_and(|p| p >= 1))
        {
            return malformed();
        }
    }
    let mut words = [0; 8];
    words[0] = if bare {
        sc::SPAWN_OP_RUN_TMP
    } else {
        sc::SPAWN_OP_RUN_TMPV
    };
    for (i, &b) in name.as_bytes().iter().enumerate() {
        words[1 + i / 8] |= (b as u64) << ((i % 8) * 8);
    }
    if bare {
        return call_words(ep, &words);
    }
    let total = argv.len() + envp.len();
    words[5] = argv.len() as u64;
    words[6] = envp.len() as u64;
    let reply = call_words(ep, &words);
    let (class, payload) = sc::spawn_reply_split(reply);
    if class != sc::SPAWN_OP_ACK {
        return reply;
    }
    if payload != total as u64 {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_FS_IO);
    }
    let mut reply = reply;
    for (seq, entry) in argv.iter().chain(envp.iter()).enumerate() {
        let mut field = [0; sc::SPAWN_ARG_FIELD_WORDS];
        sc::spawn_entry_pack(entry, &mut field);
        let mut words = [0; 8];
        words[0] = sc::SPAWN_OP_ARG;
        words[1] = seq as u64;
        words[2..6].copy_from_slice(&field);
        reply = call_words(ep, &words);
        let (class, payload) = sc::spawn_reply_split(reply);
        if class != sc::SPAWN_OP_ACK {
            return reply;
        }
        if (seq + 1 < total && payload != (seq + 1) as u64) || (seq + 1 == total && payload == 0) {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_FS_IO);
        }
    }
    reply
}
