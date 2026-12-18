// Only after Inno has completed installation. A watcher can launch and exit
// successfully before the actual island has acquired its single-instance mutex.
function MigIsReady(ReadyMutex: String): Boolean;
begin
  Result := CheckForMutexes(ReadyMutex);
  if Result then begin
    Sleep(500);
    Result := CheckForMutexes(ReadyMutex);
  end;
end;

function LaunchUpdatedMig(ExePath, ReadyMutex: String): Boolean;
var
  Attempt, Tick, Code, OldPid: Integer;
  Args: String;
begin
  Result := False;
  OldPid := StrToIntDef(ExpandConstant('{param:MIGPID|0}'), 0);
  Args := '';
  if OldPid > 0 then Args := '--after ' + IntToStr(OldPid);
  for Attempt := 1 to 3 do begin
    if MigIsReady(ReadyMutex) then begin
      Result := True;
      Exit;
    end;
    if Exec(ExePath, Args, ExtractFileDir(ExePath), SW_SHOWNORMAL, ewNoWait, Code) then begin
      for Tick := 1 to 60 do begin
        Sleep(200);
        if MigIsReady(ReadyMutex) then begin
          Result := True;
          Exit;
        end;
      end;
    end else begin
      Log(Format('mig launch failed (%d)', [Code]));
      Sleep(1000);
    end;
  end;
  Log('mig did not signal readiness after installation.');
end;
