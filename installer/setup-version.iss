{ build-lingran accepts major.minor.patch with an optional -beta.N.
  Windows' numeric version resource alone loses that suffix. }
function SplitLimenVersion(Value: String; var Core: Int64; var Beta: Integer): Boolean;
var
  I: Integer;
  Suffix: String;
begin
  Result := False;
  Beta := 0;
  I := Pos('-beta.', Value);
  if I > 0 then
  begin
    Suffix := Copy(Value, I + 6, Length(Value));
    Beta := StrToIntDef(Suffix, 0);
    if (Beta <= 0) or (IntToStr(Beta) <> Suffix) then
      Exit;
    Value := Copy(Value, 1, I - 1);
  end;
  { Reject partial, overflowing and extra components instead of rounding. }
  if StrToVersion(Value, Core) then
    Result := VersionToStr(Core) = Value + '.0';
end;

function CompareLimenVersions(Previous, PackageVersion: String; var Order: Integer): Boolean;
var
  OldCore, NewCore: Int64;
  OldBeta, NewBeta: Integer;
begin
  Result := SplitLimenVersion(Previous, OldCore, OldBeta) and
    SplitLimenVersion(PackageVersion, NewCore, NewBeta);
  if not Result then
    Exit;
  Order := ComparePackedVersion(OldCore, NewCore);
  if (Order <> 0) or (OldBeta = NewBeta) then
    Exit;
  if (OldBeta = 0) or ((NewBeta > 0) and (OldBeta > NewBeta)) then
    Order := 1
  else
    Order := -1;
end;
