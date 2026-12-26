use super::*;

pub(super) fn file_test(op: &str) -> Option<&'static str> {
    Some(match op {
        "-e" => "Exists",
        "-f" => "Regular",
        "-d" => "Directory",
        "-r" => "Readable",
        "-w" => "Writable",
        "-x" => "Executable",
        "-s" => "Nonempty",
        "-L" | "-h" => "Symlink",
        "-c" => "Character",
        "-p" => "Fifo",
        "-k" => "Sticky",
        "-b" => "Block",
        "-g" => "Setgid",
        "-u" => "Setuid",
        "-G" => "GroupOwner",
        "-O" => "UserOwner",
        "-S" => "Socket",
        "-N" => "ModifiedSinceRead",
        _ => return None,
    })
}

impl Emitter<'_> {
    pub(super) fn select_command(
        &mut self,
        node: &Stmt,
        builtin: Builtin,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        let (target, call) = match (builtin, args) {
            (Builtin::Glob, [target, patterns @ ..]) => {
                let patterns = self.words(patterns)?;
                (target, format!("sash::try_glob({patterns})"))
            }
            (Builtin::Rglob, [target, directory, patterns @ ..]) => {
                let (mut directory, ty) = self.word(directory)?;
                ensure(ty == Scalar::String, "rglob directory is not string typed")?;
                for pattern in patterns {
                    self.check_regex_word(pattern)?;
                }
                let patterns = self.next_value(std::slice::from_mut(&mut directory), |this| {
                    this.words(patterns)
                })?;
                let mut operands = [directory, patterns];
                self.sequence_operands(&mut operands);
                (
                    target,
                    format!("sash::try_rglob({}, {})", operands[0], operands[1]),
                )
            }
            _ => return self.unsupported(node, "selector argument shape"),
        };
        let (target, ty) = self.reference(id(target)?)?;
        ensure(
            ty.collection == Some(CollectionKind::Array) && ty.scalar == Scalar::String,
            "selector target is not a string array",
        )?;
        let result = self.temp(&call);
        self.open(&format!("if ({result}.result.success())"));
        self.line(&format!(
            "sash::append_batch({target}, std::move({result}.values));"
        ));
        self.close("");
        self.checked_result(
            &format!("{result}.result"),
            &format!("{result}.result.status"),
            usage,
        )
    }

    pub(super) fn chdir_command(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        let [path] = args else {
            return self.unsupported(node, "cd argument shape");
        };
        let (path, ty) = self.word(path)?;
        ensure(ty == Scalar::String, "cd operand is not string typed")?;
        let result = self.temp(&format!("sash::try_chdir({path})"));
        self.checked_result(&result, &format!("{result}.status"), usage)
    }

    pub(super) fn mkdtemp_value(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        usage: Use,
    ) -> Result<String, String> {
        let parent = match args {
            [] => Value::read(string("/tmp")),
            [parent] => {
                let (parent, ty) = self.word(parent)?;
                ensure(ty == Scalar::String, "mkdtemp parent is not string typed")?;
                parent
            }
            _ => return self.unsupported(node, "mkdtemp argument shape"),
        };
        self.path_result(&format!("sash::try_mkdtemp({parent})"), usage)
    }

    pub(super) fn getcwd_value(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        usage: Use,
    ) -> Result<String, String> {
        if !args.is_empty() {
            return self.unsupported(node, "getcwd argument shape");
        }
        self.path_result("sash::try_getcwd()", usage)
    }

    fn path_result(&mut self, call: &str, usage: Use) -> Result<String, String> {
        let result = self.temp(call);
        self.checked_result(
            &format!("{result}.result"),
            &format!("{result}.result.status"),
            usage,
        )?;
        Ok(self.temp(&format!("std::move({result}.path)")))
    }
}
