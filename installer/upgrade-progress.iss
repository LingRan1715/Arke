{ One window for entry, confirmation, progress and completion. Normal wizard
  pages remain available for errors, restarts and other exceptional paths. }
#include "setup-surface.iss"

var
  SetupSurface, ProgressTrack, ProgressFill: TPanel;
  SetupTitle, SetupDetail, SetupVersion, SetupPath: TNewStaticText;
  ChangeLocation: TNewButton;
  DoneBadge: TBitmapImage;
  OpenChoice: TNewCheckBox;
  Repairing: Boolean;
  OldNextLeft, OldNextTop, OldNextWidth, OldNextHeight: Integer;
  OldCancelLeft, OldCancelTop, OldCancelWidth, OldCancelHeight: Integer;
  MarkLeft, MarkTop, MarkWidth, MarkHeight: Integer;
  OldCaption: String;

function SurfacePanel(Host: TWinControl; Color: TColor): TPanel;
begin
  Result := TPanel.Create(WizardForm);
  Result.Parent := Host;
  Result.StyleElements := [];
  Result.ParentBackground := False;
  Result.Color := Color;
  Result.BevelOuter := bvNone;
  Result.Caption := '';
end;

function SetupLabel(Host: TWinControl): TNewStaticText;
begin
  Result := TNewStaticText.Create(Host);
  Result.Parent := Host;
  Result.StyleElements := [];
  Result.Color := SurfaceColor;
  Result.AutoSize := False;
  Result.Alignment := taCenter;
  Result.ShowAccelChar := False;
  Result.WordWrap := True;
end;

procedure SetLine(Line: TNewStaticText; Text: String; Middle, FontSize: Integer; Ink: TColor);
begin
  Line.Visible := False;
  Line.Font.Height := -Px(FontSize);
  Line.Font.Color := Ink;
  Line.Caption := Text;
  Line.SetBounds(Px(16), 0, Line.Parent.ClientWidth - Px(32), Px(22));
  Line.AdjustHeight;
  Line.Top := Px(Middle) - Line.Height div 2;
  Line.Visible := True;
end;

procedure SetHeading(Text: String; Middle, Size: Integer);
begin
  SetupTitle.Font.Name := 'Segoe UI Semibold';
  SetLine(SetupTitle, Text, Middle, Size, HeadingColor);
end;

function SetupChoice(Text: String): TNewCheckBox;
begin
  Result := TNewCheckBox.Create(WizardForm);
  Result.Parent := SetupSurface;
  Result.StyleElements := [seBorder];
  Result.Color := SurfaceColor;
  Result.Font.Color := BodyColor;
  Result.Font.Height := -Px(12);
  Result.Caption := Text;
  Result.Visible := False;
end;

function CaptionWidth(Font: TFont; Text: String): Integer;
var
  Measure: TBitmap;
begin
  Measure := TBitmap.Create;
  try
    Measure.Canvas.Font.Assign(Font);
    Result := Measure.Canvas.TextWidth(Text);
  finally
    Measure.Free;
  end;
end;

procedure CreateSurface;
begin
  SetupColors;
  OldCaption := WizardForm.Caption;
  OldNextLeft := WizardForm.NextButton.Left;
  OldNextTop := WizardForm.NextButton.Top;
  OldNextWidth := WizardForm.NextButton.Width;
  OldNextHeight := WizardForm.NextButton.Height;
  OldCancelLeft := WizardForm.CancelButton.Left;
  OldCancelTop := WizardForm.CancelButton.Top;
  OldCancelWidth := WizardForm.CancelButton.Width;
  OldCancelHeight := WizardForm.CancelButton.Height;
  MarkLeft := WizardForm.WizardSmallBitmapImage.Left;
  MarkTop := WizardForm.WizardSmallBitmapImage.Top;
  MarkWidth := WizardForm.WizardSmallBitmapImage.Width;
  MarkHeight := WizardForm.WizardSmallBitmapImage.Height;
  SetupSurface := SurfacePanel(WizardForm, SurfaceColor);
  SetupSurface.Align := alClient;
  SetupSurface.Visible := False;
  SetupTitle := SetupLabel(SetupSurface);
  SetupDetail := SetupLabel(SetupSurface);
  SetupVersion := SetupLabel(SetupSurface);
  SetupPath := SetupLabel(SetupSurface);
  SetupPath.Alignment := taLeftJustify;
  SetupPath.WordWrap := False;
  SetupPath.Font.Height := -Px(12);
  SetupPath.Font.Color := HintColor;
  SetupPath.ShowHint := True;
  ChangeLocation := TNewButton.Create(WizardForm);
  ChangeLocation.Parent := SetupSurface;
  ChangeLocation.Caption := CustomMessage('ChangeLocation');
  DesktopChoice := SetupChoice(CustomMessage('DesktopChoice'));
  DesktopChoice.Checked := WizardIsTaskSelected('desktopicon');
  OpenChoice := SetupChoice(CustomMessage('OpenAfter'));
  DoneBadge := TBitmapImage.Create(WizardForm);
  DoneBadge.Parent := SetupSurface;
  DoneBadge.AutoSize := False;
  ProgressTrack := SurfacePanel(SetupSurface, TrackColor);
  ProgressFill := SurfacePanel(ProgressTrack, AccentColor);
end;

procedure PresentSurface(LogoTop: Integer);
var
  Mark: TBitmapImage;
begin
  if SetupSurface = nil then CreateSurface;
  WizardForm.Caption := CustomMessage('SetupCaption');
  StyleFrame(WizardForm);
  WizardForm.OuterNotebook.Visible := False;
  WizardForm.Bevel.Visible := False;
  WizardForm.BackButton.Visible := False;
  SetupSurface.Visible := True;
  SetupSurface.BringToFront;
  SetupTitle.Visible := False;
  SetupDetail.Visible := False;
  SetupVersion.Visible := False;
  SetupPath.Visible := False;
  ChangeLocation.Visible := False;
  DesktopChoice.Visible := False;
  OpenChoice.Visible := False;
  DoneBadge.Visible := False;
  ProgressTrack.Visible := False;
  Mark := WizardForm.WizardSmallBitmapImage;
  Mark.Parent := SetupSurface;
  Mark.BackColor := SurfaceColor;
  Mark.Stretch := True;
  Mark.SetBounds((SetupSurface.ClientWidth - Px(58)) div 2, Px(LogoTop), Px(58), Px(58));
  Mark.Visible := True;
  { Keep Cancel available for the original caption close and Esc handling. }
  WizardForm.CancelButton.Left := -WizardForm.CancelButton.Width - Px(16);
  WizardForm.CancelButton.TabStop := False;
  WizardForm.NextButton.BringToFront;
end;

procedure RestoreSetupPage;
var
  Mark: TBitmapImage;
begin
  if (SetupSurface = nil) or not SetupSurface.Visible then Exit;
  SetupSurface.Visible := False;
  WizardForm.OuterNotebook.Visible := True;
  WizardForm.Bevel.Visible := True;
  WizardForm.Caption := OldCaption;
  Mark := WizardForm.WizardSmallBitmapImage;
  Mark.Parent := WizardForm.MainPanel;
  Mark.Stretch := False;
  Mark.SetBounds(MarkLeft, MarkTop, MarkWidth, MarkHeight);
  RestoreAction(WizardForm.NextButton);
  RestoreAction(WizardForm.CancelButton);
  WizardForm.NextButton.SetBounds(OldNextLeft, OldNextTop, OldNextWidth, OldNextHeight);
  WizardForm.CancelButton.SetBounds(OldCancelLeft, OldCancelTop, OldCancelWidth, OldCancelHeight);
  WizardForm.CancelButton.TabStop := True;
  WizardForm.CancelButton.Caption := SetupMessage(msgButtonCancel);
end;

procedure InstallStage(Text: String);
begin
  if (ProgressTrack <> nil) and ProgressTrack.Visible and SetupSurface.Visible then
  begin
    SetLine(SetupDetail, Text, 223, 12, HintColor);
    SetupSurface.Update;
  end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
var
  Width: Integer;
begin
  if (ProgressTrack = nil) or (MaxProgress <= 0) then Exit;
  Width := (Int64(CurProgress) * ProgressTrack.ClientWidth) div MaxProgress;
  if ProgressFill.Width <> Width then
  begin
    ProgressFill.Width := Width;
    ProgressTrack.Update;
  end;
end;

procedure ShowProgress(Stage: String);
var
  Title: String;
begin
  PresentSurface(69);
  WizardForm.NextButton.Visible := False;
  if Repairing then Title := CustomMessage('RepairingLimen')
  else if Upgrading then Title := CustomMessage('UpdatingLimen')
  else Title := CustomMessage('InstallingLimen');
  SetHeading(Title, 158, 23);
  ProgressTrack.SetBounds((SetupSurface.ClientWidth - Px(350)) div 2, Px(198), Px(350), Px(4));
  ProgressFill.SetBounds(0, 0, 0, ProgressTrack.Height);
  ProgressTrack.Visible := True;
  InstallStage(Stage);
end;
