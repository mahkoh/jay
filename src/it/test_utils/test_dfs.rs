use crate::it::test_error::TestResult;
use crate::utils::fuse::fuse_inode::FuseInodeWithKey;
use crate::utils::str_fmt::StrCtx;

fn lookup(dir: &FuseInodeWithKey, path: &[&str]) -> TestResult<FuseInodeWithKey> {
    let mut inode = dir.inode.clone();
    let mut key = dir.key;
    for name in path {
        let Some(dirent) = inode.clone().lookup(key, name) else {
            bail!("debugfs entry {} does not exist", name);
        };
        inode = dirent.inode;
        key = dirent.key;
    }
    Ok(FuseInodeWithKey { inode, key })
}

pub fn dfs_read(dir: &FuseInodeWithKey, path: &[&str]) -> TestResult<String> {
    let file = lookup(dir, path)?;
    let mut buf = String::new();
    file.inode.read(file.key, &mut buf, &StrCtx::default());
    Ok(buf)
}

pub fn dfs_readlink(dir: &FuseInodeWithKey, path: &[&str]) -> TestResult<String> {
    let file = lookup(dir, path)?;
    let mut buf = String::new();
    file.inode.readlink(file.key, 0, &mut buf);
    Ok(buf)
}
