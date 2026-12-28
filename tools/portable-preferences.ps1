# Windows PowerShell 5.1. Included only by the project switcher.
# Keep this list aligned with Settings in crates/app/src/settings.rs. Startup,
# system integration, updates, remote accounts, history and sessions stay local.
$preferenceKeys = @(
    'desktop_menu', 'menu_hidden', 'menu_order', 'menu_layout', 'menu_pinned', 'menu_pin_owners',
    'menu_pin_types', 'menu_pin_seen', 'menu_pin_verbs', 'expand_more_options', 'copy_path_style',
    'file_icons', 'text_size', 'font_weight', 'theme', 'dark_shade', 'accent', 'tint', 'material', 'backdrop', 'font', 'language',
    'background_image', 'background_opacity', 'ui_scale', 'density', 'tab_layout', 'tab_strip_place',
    'sidebar_collapsed', 'sidebar_peek', 'sidebar_follow', 'sidebar_width', 'sidebar_split',
    'collapsed_sections', 'hidden_sections', 'hidden_places', 'sidebar_order', 'sidebar_foot', 'place_order',
    'pane_bar_order', 'pane_bar_hidden', 'nav_hidden', 'nav_sidebar_top', 'nav_pane_bar',
    'preview_pane', 'preview_width', 'preview_split', 'preview_info_hidden',
    'show_hidden', 'show_protected', 'hide_dotfiles', 'show_extensions', 'show_thumbnails',
    'sort_by', 'sort_descending', 'folders', 'default_view', 'default_icon_size', 'remember_folder_views',
    'folder_sizes', 'show_checkboxes', 'status_chip', 'group_rows', 'details_tree', 'full_dates',
    'show_modified', 'show_created', 'show_type', 'show_size', 'show_extension', 'show_attributes',
    'show_link_target', 'show_dimensions', 'column_order', 'column_widths', 'column_view_widths',
    'decimal_sizes', 'kb_sizes', 'shortcuts', 'pinned', 'favorite_files', 'favorites',
    'favorite_names', 'place_names', 'recycle_pinned'
)

function Read-ArkePreferences([string]$File, [string]$Label) {
    $item = Get-Item -LiteralPath $File -Force -ErrorAction SilentlyContinue
    if (!$item -or $item.PSIsContainer -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw "$Label 设置文件缺失或指向其他位置，请检查 $File"
    }
    try {
        $raw = [IO.File]::ReadAllText($File, [Text.UTF8Encoding]::new($false, $true))
        $obj = ConvertFrom-Json -InputObject $raw -ErrorAction Stop
        if (!$raw.TrimStart().StartsWith('{') -or !$obj.tab_layout -or !$obj.density) { throw 'invalid settings' }
        foreach ($key in 'menu_hidden','menu_order','menu_layout','menu_pinned','pinned','favorite_files','favorites') {
            if ($null -ne $obj.$key -and $obj.$key -isnot [array]) { throw 'invalid list' }
        }
        foreach ($key in 'desktop_menu','expand_more_options','show_hidden','keep_running') {
            if ($null -ne $obj.$key -and $obj.$key -isnot [bool]) { throw 'invalid switch' }
        }
        return $obj
    } catch {
        # JSON errors can contain the whole document, including personal paths.
        throw "$Label 设置无法读取或格式不正确，请检查 $File"
    }
}

function Get-ArkePreferenceHash([string]$File) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = [IO.File]::OpenRead($File)
        try { return [Convert]::ToBase64String($sha.ComputeHash($stream)) }
        finally { $stream.Dispose() }
    } finally { $sha.Dispose() }
}

function Get-ArkePreferencePlan {
    Assert-RealDirectory $installedData
    Assert-RealDirectory $data
    $source = Join-Path $installedData 'settings.json'
    $file = Join-Path $data 'settings.json'
    if ($source -eq $file) { throw '安装版和便携版设置路径重合，未同步。' }
    $from = Read-ArkePreferences $source '安装版'
    $original = $null
    $to = [pscustomobject]@{}
    if (Test-Path -LiteralPath $file) {
        $original = Get-ArkePreferenceHash $file
        $to = Read-ArkePreferences $file '便携版'
        if ($false -eq $to.keep_running) { throw '请先在便携版设置中打开后台运行，否则关窗后测试会结束。' }
    }
    if (!$original) {
        # The project launchers explicitly need a resident, independent of the regular install.
        $to | Add-Member -NotePropertyName keep_running -NotePropertyValue $true
    }
    $before = ConvertTo-Json -InputObject $to -Depth 100 -Compress
    foreach ($key in $preferenceKeys) {
        $value = $from.PSObject.Properties[$key]
        if ($null -ne $value) {
            # Preserve null, false, [] and single-element arrays as stored.
            $field = $to.PSObject.Properties[$key]
            if ($field) { $field.Value = $value.Value }
            else { $to | Add-Member -NotePropertyName $key -NotePropertyValue $value.Value }
        }
    }
    # Only the menu came from another schema. Never downgrade the target file
    # (that would rerun unrelated migrations, including network thumbnails).
    $to.PSObject.Properties.Remove('portable_menu_version')
    if ($from.PSObject.Properties['menu_layout'] -or $from.PSObject.Properties['menu_order']) {
        if (!$from.PSObject.Properties['menu_layout']) { $to.PSObject.Properties.Remove('menu_layout') }
        if (!$from.PSObject.Properties['menu_order']) { $to.PSObject.Properties.Remove('menu_order') }
        if (([int]$from.version -lt 3) -ne ([int]$to.version -lt 3)) {
            $to | Add-Member -NotePropertyName portable_menu_version -NotePropertyValue ([int]$from.version)
        }
    }
    # Acrylic is saved as material=mica plus backdrop=acrylic. Leaving the
    # portable marker behind would override a change to an ordinary material.
    if ($from.material -and !$from.PSObject.Properties['backdrop']) {
        $to.PSObject.Properties.Remove('backdrop')
    }
    $json = ConvertTo-Json -InputObject $to -Depth 100 -Compress
    [pscustomobject]@{ File=$file; Original=$original; Json=$json; Changed=($before -cne $json) }
}

function Sync-ArkePreferences {
    $plan = Get-ArkePreferencePlan
    if (!$plan.Changed) {
        Write-Host '便携版的日常偏好已与安装版一致。'
        return
    }
    if ((Test-InstalledRunning) -or (Get-PortableProcesses)) { throw '程序仍在运行，未写入设置。' }
    $id = [Guid]::NewGuid().ToString('N')
    $file = $plan.File
    $tmp = Join-Path $data "settings.sync-$id.tmp"
    $backup = $null
    $stream = [IO.File]::Open($tmp, 'CreateNew', 'Write', 'None')
    try {
        try {
            $bytes = [Text.UTF8Encoding]::new($false).GetBytes($plan.Json)
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Flush($true)
        } finally { $stream.Dispose() }
        $null = Read-ArkePreferences $tmp '待同步的便携版'
        $written = Get-ArkePreferenceHash $tmp
        if ($plan.Original) {
            if ((Get-ArkePreferenceHash $file) -cne $plan.Original) {
                throw '便携版设置刚被其他程序修改，未覆盖，请重试。'
            }
            $backup = Join-Path $data "settings.before-sync-$id.bak"
            [IO.File]::Replace($tmp, $file, $backup)
            Write-Host "已备份原便携版设置  $backup"
        } else {
            [IO.File]::Move($tmp, $file)
        }
    } finally {
        if (Test-Path -LiteralPath $tmp -PathType Leaf) { Remove-Item -LiteralPath $tmp }
    }
    Write-Host '已从安装版同步菜单、外观、文件显示、快捷键和收藏。'
    [pscustomobject]@{ File=$file; Backup=$backup; Original=$plan.Original; Written=$written }
}

function Undo-ArkePreferenceSync($Sync) {
    if (!$Sync) { return }
    if ((Get-ArkePreferenceHash $Sync.File) -cne $Sync.Written) {
        Write-Warning "启动后便携版设置已有新改动，已保留现状。原备份 $($Sync.Backup)"
        return
    }
    if ($Sync.Backup) {
        if ((Get-ArkePreferenceHash $Sync.Backup) -cne $Sync.Original) {
            throw '原便携版设置备份已改变，停止自动恢复。'
        }
        # Windows PowerShell 5.1 converts $null to an empty (invalid) path here.
        [IO.File]::Replace($Sync.Backup, $Sync.File, [NullString]::Value)
    } else {
        # Only the new file created for this failed first launch.
        Remove-Item -LiteralPath $Sync.File
    }
    Write-Host '已撤销本次便携设置同步。'
}
