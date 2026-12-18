// Copy into Setup's private temporary folder. Stage the verified copy next
// to the destination so replacement is atomic even with TEMP on another drive.
function MoveFileEx(OldName, NewName: String; Flags: Cardinal): Boolean;
  external 'MoveFileExW@kernel32.dll stdcall';

function MakeTempName(Directory, Prefix: String; Unique: Cardinal; Buffer: String): Cardinal;
  external 'GetTempFileNameW@kernel32.dll stdcall';

function BackupMigFile(Path, Backup: String): Boolean;
begin
  Result := False;
  if not FileExists(Path) then Exit;
  try
    if FileCopy(Path, Backup, True) then
      Result := GetSHA256OfFile(Path) = GetSHA256OfFile(Backup);
  except
    Log('Failed to verify mig backup');
  end;
end;

function RestoreMigFile(Path, Backup: String): Boolean;
var
  Staged: String;
begin
  Result := False;
  if not FileExists(Backup) then Exit;
  try
    SetLength(Staged, 261);
    if MakeTempName(ExtractFileDir(Path), 'mig', 0, Staged) = 0 then Exit;
    SetLength(Staged, Pos(#0, Staged) - 1);
    if FileCopy(Backup, Staged, False) then
      if GetSHA256OfFile(Staged) = GetSHA256OfFile(Backup) then
        Result := MoveFileEx(Staged, Path, 9);
    if not Result then DeleteFile(Staged);
  except
    Log('Failed to restore mig backup');
  end;
end;
