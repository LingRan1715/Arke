{ All file checks still run through the setup engine and its directory helper.
  Editing the proposed path does not create the installation directory. }
var
  FolderEdit: TNewEdit;
  FolderFeedback: TNewStaticText;
  AwaitingExit, ApprovedDirectory: String;

procedure ShowLocation(AllowChange: Boolean);
var
  Prefix, Path: String;
  X, RightEdge, Mid, Width, Space: Integer;
begin
  Prefix := CustomMessage('InstallLocation') + CustomMessage('LocationSeparator');
  if CustomMessage('LocationSeparator') = ':' then Prefix := Prefix + ' ';
  Path := WizardDirValue;
  X := Px(24);
  RightEdge := SetupSurface.ClientWidth - X;
  Mid := SetupSurface.ClientHeight - Px(31);
  DesktopChoice.Visible := AllowChange;
  ChangeLocation.Visible := AllowChange;
  if AllowChange then
  begin
    Width := CaptionWidth(DesktopChoice.Font, DesktopChoice.Caption) + Px(25);
    DesktopChoice.SetBounds(RightEdge - Width, Mid - Px(12), Width, Px(24));
    StyleAction(ChangeLocation, TextAction, 12);
    Width := CaptionWidth(ChangeLocation.Font, ChangeLocation.Caption) + Px(16);
    ChangeLocation.SetBounds(0, Mid - Px(13), Width, Px(26));
    RightEdge := DesktopChoice.Left - Width - Px(8);
  end;
  Space := RightEdge - X - CaptionWidth(SetupPath.Font, Prefix);
  if Space < Px(92) then Prefix := '';
  Space := RightEdge - X - CaptionWidth(SetupPath.Font, Prefix);
  SetupPath.Caption := Prefix + MinimizePathName(Path, SetupPath.Font, Space);
  SetupPath.Hint := Path;
  Width := CaptionWidth(SetupPath.Font, SetupPath.Caption) + Px(2);
  if Width > RightEdge - X then Width := RightEdge - X;
  SetupPath.SetBounds(X, Mid - Px(8), Width, Px(20));
  SetupPath.Visible := True;
  ChangeLocation.Left := X + Width;
end;

procedure PickFolder(Sender: TObject);
var
  Path: String;
begin
  Path := FolderEdit.Text;
  if BrowseForFolder(CustomMessage('FolderTitle'), Path, False) then
    FolderEdit.Text := Path;
end;

procedure DefaultFolder(Sender: TObject);
begin
  FolderEdit.Text := ExpandConstant('{commonpf64}\Limen');
  FolderEdit.SelectAll;
  FolderFeedback.Caption := '';
end;

function FolderAction(Form: TSetupForm; Text: String; X, Y, Width, Kind: Integer): TNewButton;
begin
  Result := TNewButton.Create(Form);
  Result.Parent := Form;
  Result.Caption := Text;
  Result.SetBounds(Px(X), Px(Y), Px(Width), Px(32));
  StyleAction(Result, Kind, 13);
end;

procedure EditLocation(Sender: TObject);
var
  Form: TSetupForm;
  Title: TNewStaticText;
  Confirm, Cancel: TNewButton;
  Path, Problem: String;
begin
  if Upgrading then Exit;
  Form := CreateCustomForm(Px(448), Px(210), True, True);
  try
    Form.Caption := CustomMessage('FolderTitle');
    StyleFrame(Form);
    Title := SetupLabel(Form);
    Title.Alignment := taLeftJustify;
    SetLine(Title, CustomMessage('InstallLocation'), 26, 14, HeadingColor);
    FolderEdit := TNewEdit.Create(Form);
    FolderEdit.Parent := Form;
    FolderEdit.Text := WizardDirValue;
    FolderEdit.SetBounds(Px(16), Px(48), Px(316), Px(26));
    Title.FocusControl := FolderEdit;
    FolderAction(Form, SetupMessage(msgButtonBrowse), 340, 44, 92, OtherAction).OnClick := @PickFolder;
    FolderFeedback := SetupLabel(Form);
    FolderFeedback.Alignment := taLeftJustify;
    SetLine(FolderFeedback, CustomMessage('UnsafePath'), 116, 12, HintColor);
    FolderAction(Form, CustomMessage('DefaultLocation'), 16, 162, 198, TextAction).OnClick := @DefaultFolder;
    Confirm := FolderAction(Form, SetupMessage(msgButtonOK), 240, 162, 92, PrimaryAction);
    Confirm.Default := True;
    Confirm.ModalResult := mrOK;
    Cancel := FolderAction(Form, SetupMessage(msgButtonCancel), 340, 162, 92, OtherAction);
    Cancel.Cancel := True;
    Cancel.ModalResult := mrCancel;
    Form.FlipAndCenterIfNeeded(True, WizardForm, False);
    repeat
      Form.ActiveControl := FolderEdit;
      if Form.ShowModal <> mrOK then Exit;
      Path := RemoveBackslashUnlessRoot(Trim(FolderEdit.Text));
      Problem := CheckDirectory(Path, False);
      if Problem = '' then
      begin
        WizardForm.DirEdit.Text := Path;
        ShowLocation(True);
        Exit;
      end;
      if not HighContrastActive then
        if DarkSetup then FolderFeedback.Font.Color := $A5A3FF
        else FolderFeedback.Font.Color := $3323B4;
      FolderFeedback.Caption := Problem;
      FolderEdit.SelectAll;
    until False;
  finally
    Form.Free;
    FolderFeedback := nil;
    FolderEdit := nil;
  end;
end;

procedure PrimaryButton(Text: String; Enabled: Boolean);
var
  Button: TNewButton;
  Width: Integer;
begin
  Button := WizardForm.NextButton;
  Button.Caption := Text;
  Button.Enabled := Enabled;
  Button.Visible := True;
  StyleAction(Button, PrimaryAction, 14);
  Width := CaptionWidth(Button.Font, Text) + Px(32);
  if Width < Px(176) then Width := Px(176);
  Button.SetBounds((WizardForm.ClientWidth - Width) div 2, Px(248), Width, Px(39));
  Button.BringToFront;
  if Enabled then WizardForm.ActiveControl := Button;
end;

procedure ShowSetupPage;
var
  Order: Integer;
  Previous, Problem, Status, Action: String;
begin
  PresentSurface(34);
  ApprovedDirectory := '';
  AwaitingExit := '';
  Problem := CheckInstalledVersion(Previous, Order);
  Upgrading := MachineInstalled;
  Repairing := Upgrading and (Problem = '') and (Order = 0);
  SetHeading('Limen', 124, 32);
  SetLine(SetupDetail, CustomMessage('SetupTagline'), 162, 13, BodyColor);
  Action := CustomMessage('InstallNow');
  if Problem <> '' then Status := Problem
  else if not Upgrading then
    Status := FmtMessage(CustomMessage('FirstVersion'), ['{#AppVersion}'])
  else if Repairing then
  begin
    Status := FmtMessage(CustomMessage('SameVersion'), [Previous]);
    Action := CustomMessage('RepairNow');
  end else begin
    Status := FmtMessage(CustomMessage('UpgradeFrom'), [Previous, '{#AppVersion}']);
    Action := CustomMessage('UpgradeNow');
  end;
  SetLine(SetupVersion, Status, 210, 12, HintColor);
  ChangeLocation.OnClick := @EditLocation;
  ShowLocation(not Upgrading);
  PrimaryButton(Action, Problem = '');
end;

procedure ShowRunningPage;
var
  Width, X: Integer;
  Accept, Decline: TNewButton;
begin
  AwaitingExit := WizardDirValue;
  SetupDetail.Visible := False;
  SetHeading(CustomMessage('RunningTitle'), 128, 24);
  SetLine(SetupVersion, CustomMessage('ExitNotice'), 183, 13, BodyColor);
  ShowLocation(False);
  Accept := WizardForm.NextButton;
  Decline := WizardForm.CancelButton;
  Accept.Caption := CustomMessage('QuitAndInstall');
  Decline.Caption := CustomMessage('CancelSetup');
  Width := Px(126);
  if WizardForm.CalculateButtonWidth([Accept.Caption, Decline.Caption]) > Width then
    Width := WizardForm.CalculateButtonWidth([Accept.Caption, Decline.Caption]);
  X := (WizardForm.ClientWidth - Width * 2 - Px(9)) div 2;
  Accept.SetBounds(X, Px(238), Width, Px(37));
  Decline.SetBounds(X + Width + Px(9), Px(238), Width, Px(37));
  StyleAction(Accept, PrimaryAction, 13);
  StyleAction(Decline, OtherAction, 13);
  Decline.Visible := True;
  Decline.TabStop := True;
  Decline.BringToFront;
  { Holding Enter on Update must not silently authorize closing the app. }
  WizardForm.ActiveControl := Decline;
end;

procedure ShowDoneBadge;
var
  Size: Integer;
  Canvas: TCanvas;
begin
  Size := Px(26);
  DoneBadge.SetBounds(SetupSurface.ClientWidth div 2 + Px(10), Px(74), Size, Size);
  DoneBadge.Bitmap.Width := Size;
  DoneBadge.Bitmap.Height := Size;
  Canvas := DoneBadge.Bitmap.Canvas;
  Canvas.Brush.Color := SurfaceColor;
  Canvas.Pen.Color := SurfaceColor;
  Canvas.Rectangle(0, 0, Size, Size);
  { Continue the icon in the upper-left corner of the success badge. }
  Canvas.Pen.Color := clBlack;
  Canvas.Brush.Color := clBlack;
  Canvas.Rectangle(0, 0, Px(10), Px(10));
  Canvas.Brush.Color := SurfaceColor;
  Canvas.Pen.Color := SurfaceColor;
  Canvas.Ellipse(0, 0, Size, Size);
  if HighContrastActive then Canvas.Brush.Color := clWindowText
  else if DarkSetup then Canvas.Brush.Color := $A7E27C
  else Canvas.Brush.Color := $507708;
  Canvas.Pen.Color := Canvas.Brush.Color;
  Canvas.Ellipse(Px(2), Px(2), Size - Px(2), Size - Px(2));
  Canvas.Pen.Color := SurfaceColor;
  Canvas.Pen.Width := Px(2);
  Canvas.MoveTo(Px(8), Px(13));
  Canvas.LineTo(Px(12), Px(17));
  Canvas.LineTo(Px(19), Px(9));
  DoneBadge.BringToFront;
  DoneBadge.Visible := True;
end;

procedure OpenChoiceChanged(Sender: TObject);
begin
  WizardForm.RunList.Checked[0] := OpenChoice.Checked;
end;

procedure ShowReadyPage;
var
  Title, Detail: String;
  Width: Integer;
begin
  PresentSurface(36);
  ShowDoneBadge;
  if Repairing then
  begin
    Title := CustomMessage('RepairDone');
    Detail := CustomMessage('RepairedVersion');
  end else if Upgrading then
  begin
    Title := CustomMessage('UpgradeDone');
    Detail := CustomMessage('UpdatedVersion');
  end else begin
    Title := CustomMessage('InstallDone');
    Detail := CustomMessage('InstalledVersion');
  end;
  SetHeading(Title, 125, 24);
  SetLine(SetupDetail, FmtMessage(Detail, ['{#AppVersion}']), 164, 13, BodyColor);
  if WizardForm.RunList.Items.Count > 0 then
  begin
    OpenChoice.Checked := WizardForm.RunList.Checked[0];
    OpenChoice.OnClick := @OpenChoiceChanged;
    Width := CaptionWidth(OpenChoice.Font, OpenChoice.Caption) + Px(24);
    OpenChoice.SetBounds((SetupSurface.ClientWidth - Width) div 2, Px(203), Width, Px(24));
    OpenChoice.Visible := True;
  end;
  PrimaryButton(SetupMessage(msgButtonFinish), True);
end;
