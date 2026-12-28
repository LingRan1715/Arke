{ Shared surface for the installer. Keep real Inno buttons so that keyboard,
  accessibility, validation and the original navigation events stay intact. }
type
  TButtonPaint = record
    DC, Erase, X1, Y1, X2, Y2, Restore, Update: LongWord;
    Reserved: array[0..7] of LongWord;
  end;

const
  PrimaryAction = 1;
  OtherAction = 2;
  TextAction = 3;

var
  SurfaceColor, HeadingColor, BodyColor, HintColor, AccentColor, TrackColor: TColor;
  DarkSetup: Boolean;
  PaintCallback: LongWord;
  Styled: array[1..6] of TNewButton;

function Px(Value: Integer): Integer;
begin
  Result := (Value * WizardForm.Font.PixelsPerInch + 48) div 96;
end;

function CaptionAttribute(Wnd: HWND; Attribute: Integer; var Color: TColor; Size: Integer): Integer;
  external 'DwmSetWindowAttribute@dwmapi.dll stdcall setuponly';
function WatchButton(Wnd: HWND; Handler, Id, Data: LongWord): Boolean;
  external 'SetWindowSubclass@comctl32.dll stdcall setuponly';
function ForgetButton(Wnd: HWND; Handler, Id: LongWord): Boolean;
  external 'RemoveWindowSubclass@comctl32.dll stdcall setuponly';
function NextHandler(Wnd: HWND; Msg, WParam, LParam: LongWord): LongWord;
  external 'DefSubclassProc@comctl32.dll stdcall setuponly';
function BeginButtonPaint(Wnd: HWND; var Paint: TButtonPaint): LongWord;
  external 'BeginPaint@user32.dll stdcall setuponly';
function EndButtonPaint(Wnd: HWND; var Paint: TButtonPaint): Boolean;
  external 'EndPaint@user32.dll stdcall setuponly';
function CopyPixels(Dest, X, Y, W, H, Source, SX, SY, Mode: Integer): Boolean;
  external 'BitBlt@gdi32.dll stdcall setuponly';

procedure SetupColors;
begin
  DarkSetup := IsDarkInstallMode;
  if HighContrastActive then
  begin
    SurfaceColor := clWindow;
    HeadingColor := clWindowText;
    BodyColor := clWindowText;
    HintColor := clWindowText;
    AccentColor := clHighlight;
    TrackColor := clGrayText;
    Exit;
  end;
  { TColor stores the blue component first. }
  if DarkSetup then
  begin
    SurfaceColor := $2F2824;
    HeadingColor := $FCF7F5;
    BodyColor := $EFE5DE;
    HintColor := $CFBEB2;
    AccentColor := $FFCD60;
    TrackColor := $554A42;
  end else begin
    SurfaceColor := $F4EFEC;
    HeadingColor := $241C17;
    BodyColor := $5F4936;
    HintColor := $7F6A58;
    AccentColor := $C06700;
    TrackColor := $DFD5CE;
  end;
end;

procedure StyleFrame(Form: TForm);
begin
  Form.StyleElements := [];
  Form.Color := SurfaceColor;
  if not HighContrastActive then
  begin
    { Unsupported attributes on Windows 10 leave the native caption intact. }
    CaptionAttribute(Form.Handle, 35, SurfaceColor, 4);
    CaptionAttribute(Form.Handle, 36, HeadingColor, 4);
  end;
end;

procedure DrawAction(Button: TNewButton; DC: LongWord; Kind: Integer);
var
  Image: TBitmap;
  Canvas: TCanvas;
  W, H, State, Radius, Y: Integer;
  Fill, Edge, Ink: TColor;
  Caption: String;
begin
  W := Button.Width;
  H := Button.Height;
  if (W <= 0) or (H <= 0) or (DC = 0) then Exit;
  State := SendMessage(Button.Handle, $00F2, 0, 0); { BM_GETSTATE }
  Caption := Button.Caption;
  StringChangeEx(Caption, '&', '', True);
  Fill := SurfaceColor;
  Edge := Fill;
  Ink := AccentColor;
  if not Button.Enabled then
  begin
    if DarkSetup then
    begin
      Fill := $393330;
      Ink := $968C84;
    end else begin
      Fill := $EDE9E6;
      Ink := $A99D93;
    end;
    Edge := TrackColor;
  end else if Kind = PrimaryAction then
  begin
    Fill := AccentColor;
    if DarkSetup then
    begin
      Ink := $20170D;
      if State and 4 <> 0 then Fill := $DBA444
      else if State and $200 <> 0 then Fill := $FFD67B;
    end else begin
      Ink := clWhite;
      if State and 4 <> 0 then Fill := $C88334
      else if State and $200 <> 0 then Fill := $C67619;
    end;
    Edge := Fill;
  end else if (Kind = OtherAction) or (State and $204 <> 0) then
  begin
    Ink := BodyColor;
    if DarkSetup then Fill := $403730 else Fill := $FEFCFB;
    if State and 4 <> 0 then Fill := TrackColor;
    Edge := TrackColor;
  end;
  Image := TBitmap.Create;
  try
    Image.Width := W;
    Image.Height := H;
    Canvas := Image.Canvas;
    Canvas.Pen.Color := SurfaceColor;
    Canvas.Brush.Color := SurfaceColor;
    Canvas.Rectangle(0, 0, W, H);
    Canvas.Brush.Color := Fill;
    Canvas.Pen.Color := Edge;
    Radius := Px(10);
    Canvas.RoundRect(0, 0, W, H, Radius, Radius);
    Canvas.Font.Assign(Button.Font);
    Canvas.Font.Color := Ink;
    Y := (H - Canvas.TextHeight(Caption)) div 2;
    if State and 4 <> 0 then Y := Y + Px(1);
    Canvas.TextOut((W - Canvas.TextWidth(Caption)) div 2, Y, Caption);
    if Button.Focused and (SendMessage(Button.Handle, $0129, 0, 0) and 1 = 0) then
    begin
      Canvas.Brush.Style := bsClear;
      Canvas.Pen.Color := Ink;
      Canvas.RoundRect(Px(3), Px(3), W - Px(3), H - Px(3), Px(6), Px(6));
    end;
    CopyPixels(DC, 0, 0, W, H, Canvas.Handle, 0, 0, $CC0020);
  finally
    Image.Free;
  end;
end;

function ActionMessages(Wnd: HWND; Msg, WParam, LParam, Id, Kind: LongWord): LongWord;
var
  Paint: TButtonPaint;
  Button: TNewButton;
  DC: LongWord;
begin
  { The callback is attached only to our own controls, on the wizard thread. }
  if Msg = $0082 then   { WM_NCDESTROY }
  begin
    ForgetButton(Wnd, PaintCallback, Id);
    Styled[Id] := nil;
  end;
  if Msg = $0014 then
  begin
    Result := 1;
    Exit;
  end;
  if (Msg = $000F) or (Msg = $0318) then  { WM_PAINT / WM_PRINTCLIENT }
  begin
    Button := Styled[Id];
    if Msg = $000F then DC := BeginButtonPaint(Wnd, Paint)
    else DC := WParam;
    try
      DrawAction(Button, DC, Kind);
    finally
      if Msg = $000F then EndButtonPaint(Wnd, Paint);
    end;
    Result := 0;
    Exit;
  end;
  Result := NextHandler(Wnd, Msg, WParam, LParam);
end;

procedure StyleAction(Button: TNewButton; Kind, TextSize: Integer);
var
  I: Integer;
begin
  Button.Font.Height := -Px(TextSize);
  if HighContrastActive then Exit;
  Button.StyleElements := [];
  if PaintCallback = 0 then PaintCallback := CreateCallback(@ActionMessages);
  for I := 1 to 6 do
    if (Styled[I] = nil) or (Styled[I] = Button) then
    begin
      Styled[I] := Button;
      if not WatchButton(Button.Handle, PaintCallback, I, Kind) then
        Log('Limen: using the standard Windows button.');
      Button.Invalidate;
      Exit;
    end;
end;

procedure RestoreAction(Button: TNewButton);
var
  I: Integer;
begin
  for I := 1 to 6 do
    if Styled[I] = Button then
    begin
      ForgetButton(Button.Handle, PaintCallback, I);
      Styled[I] := nil;
    end;
  Button.StyleElements := [seFont, seClient, seBorder];
  Button.Font.Assign(WizardForm.Font);
end;

{ Setup can unload Pascal callbacks before it destroys the wizard's controls.
  Detach even the hidden location and consent buttons on every exit path. }
<event('DeinitializeSetup')>
procedure DetachSetupButtons;
var
  I: Integer;
begin
  for I := 1 to 6 do
    if Styled[I] <> nil then
    begin
      ForgetButton(Styled[I].Handle, PaintCallback, I);
      Styled[I] := nil;
    end;
end;
