use crate::config::Language;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub app_name: &'static str,
    pub btn_settings: &'static str,
    pub btn_reset: &'static str,
    pub btn_confirm: &'static str,
    pub btn_cancel: &'static str,
    pub badge_admin: &'static str,
    pub badge_standard: &'static str,

    // Flyout overview
    pub label_physical: &'static str,
    pub label_virtual: &'static str,
    pub label_system_ws: &'static str,
    pub label_processes: &'static str,
    pub btn_clean: &'static str,
    pub btn_elevate_clean: &'static str,
    pub btn_cleaning: &'static str,
    pub status_freed_prefix: &'static str,
    pub status_no_gain: &'static str,
    pub status_need_admin: &'static str,
    pub status_no_area: &'static str,

    // Confirmation & notifications
    pub confirm_clean_title: &'static str,
    pub confirm_clean_body: &'static str,
    pub warn_area_title: &'static str,
    pub warn_standby_body: &'static str,
    pub warn_modified_body: &'static str,

    // Settings sidebar tabs (3 tabs)
    pub tab_general: &'static str,
    pub tab_cleaning: &'static str,
    pub tab_tray: &'static str,

    // General tab
    pub grp_options: &'static str,
    pub opt_autostart: &'static str,
    pub opt_start_minimized: &'static str,
    pub opt_confirm_clean: &'static str,
    pub opt_skip_uac: &'static str,
    pub opt_skip_uac_hint: &'static str,
    pub grp_language: &'static str,
    pub opt_select_language: &'static str,
    pub lang_auto: &'static str,

    // Memory Cleaning tab
    pub grp_clean_areas: &'static str,
    pub area_working_set: &'static str,
    pub area_system_cache: &'static str,
    pub area_modified_page: &'static str,
    pub area_standby: &'static str,
    pub area_standby_low: &'static str,
    pub area_modified_file: &'static str,
    pub area_registry_cache: &'static str,
    pub area_combine_lists: &'static str,
    pub grp_auto_manage: &'static str,
    pub opt_auto_threshold: &'static str,
    pub opt_auto_interval: &'static str,
    pub unit_minutes: &'static str,

    // Tray icon tab (merged Appearance + Tray)
    pub grp_threshold_and_color: &'static str,
    pub opt_warn_threshold: &'static str,
    pub opt_danger_threshold: &'static str,
    pub opt_font: &'static str,
    pub color_text: &'static str,
    pub color_text_auto: &'static str,
    pub grp_mouse_control: &'static str,
    pub opt_left_click: &'static str,
    pub opt_middle_click: &'static str,
    pub action_show_flyout: &'static str,
    pub action_clean: &'static str,
    pub action_none: &'static str,

    // Context menu
    pub menu_clean: &'static str,
    pub menu_areas: &'static str,
    pub menu_when_above: &'static str,
    pub menu_interval: &'static str,
    pub menu_disabled: &'static str,
    pub menu_settings: &'static str,
    pub menu_elevate: &'static str,
    pub menu_exit: &'static str,

    // Multi-line tooltip labels
    pub tip_physical: &'static str,
    pub tip_virtual: &'static str,
    pub tip_system_ws: &'static str,
}

pub const ZH_CN: Strings = Strings {
    app_name: "MemPure",
    btn_settings: "设置",
    btn_reset: "重置",
    btn_confirm: "确认",
    btn_cancel: "取消",
    badge_admin: "管理员",
    badge_standard: "标准",

    label_physical: "物理内存",
    label_virtual: "虚拟内存",
    label_system_ws: "系统工作集",
    label_processes: "进程",
    btn_clean: "清理内存",
    btn_elevate_clean: "以管理员重启并清理",
    btn_cleaning: "正在清理...",
    status_freed_prefix: "已释放",
    status_no_gain: "当前已较干净",
    status_need_admin: "需要管理员权限",
    status_no_area: "请先勾选清理区域",

    confirm_clean_title: "MemPure",
    confirm_clean_body: "确定要立即清理所选内存区域吗？",
    warn_area_title: "风险提示 — MemPure",
    warn_standby_body: "启用「备用列表*」会清空 Windows 预加载的程序与文件缓存。\n\n可能导致切换软件、打开文件或玩游戏时出现短暂卡顿或掉帧，且该设置会同时作用于自动清理。\n\n确定要启用吗？",
    warn_modified_body: "启用「修改页面列表*」会强制将内存中尚未写回的脏页立即刷入磁盘。\n\n在高负载或自动清理触发时可能引起瞬时磁盘写入高峰与短暂卡顿，长期频繁触发会略微增加 SSD 写入量。\n\n确定要启用吗？",

    tab_general: "常规",
    tab_cleaning: "内存清理",
    tab_tray: "托盘图标",

    grp_options: "选项",
    opt_autostart: "开机自启",
    opt_start_minimized: "最小化启动（不显示窗口）",
    opt_confirm_clean: "在内存清理前手动确认",
    opt_skip_uac: "跳过“用户账户控制 (UAC)”提示",
    opt_skip_uac_hint: "通过计划任务静默获取管理员权限",
    grp_language: "语言 (Language)",
    opt_select_language: "选择语言",
    lang_auto: "跟随系统",

    grp_clean_areas: "要清理的内存区域",
    area_working_set: "工作集 (Working set)",
    area_system_cache: "系统文件缓存 (System file cache)",
    area_modified_page: "修改页面列表* (Modified page list)",
    area_standby: "备用列表* (Standby list)",
    area_standby_low: "低优先级备用列表 (without priority)",
    area_modified_file: "修改文件缓存 (Modified file cache)",
    area_registry_cache: "注册表缓存 (Registry cache, Win8.1+)",
    area_combine_lists: "合并内存列表 (Combine memory lists)",
    grp_auto_manage: "自动管理内存",
    opt_auto_threshold: "占用达阈值时清理 (%)",
    opt_auto_interval: "每隔指定时间清理 (分钟)",
    unit_minutes: "分钟",

    grp_threshold_and_color: "阈值与外观",
    opt_warn_threshold: "“警告级别”阈值与背景色",
    opt_danger_threshold: "“危险级别”阈值与背景色",
    opt_font: "字体",
    color_text: "文本颜色（右键恢复自动）",
    color_text_auto: "自动",
    grp_mouse_control: "鼠标控制",
    opt_left_click: "左键单击",
    opt_middle_click: "中键单击",
    action_show_flyout: "打开/隐藏面板",
    action_clean: "清理内存",
    action_none: "无操作",

    menu_clean: "清理内存...",
    menu_areas: "清理区域",
    menu_when_above: "清理界限",
    menu_interval: "清理间隔",
    menu_disabled: "禁用",
    menu_settings: "设置...",
    menu_elevate: "以管理员身份重启",
    menu_exit: "退出",

    tip_physical: "物理内存",
    tip_virtual: "虚拟内存",
    tip_system_ws: "系统工作集",
};

pub const ZH_TW: Strings = Strings {
    app_name: "MemPure",
    btn_settings: "設定",
    btn_reset: "重設",
    btn_confirm: "確認",
    btn_cancel: "取消",
    badge_admin: "管理員",
    badge_standard: "標準",

    label_physical: "實體記憶體",
    label_virtual: "虛擬記憶體",
    label_system_ws: "系統工作集",
    label_processes: "處理程序",
    btn_clean: "清理記憶體",
    btn_elevate_clean: "以管理員重啟並清理",
    btn_cleaning: "正在清理...",
    status_freed_prefix: "已釋放",
    status_no_gain: "目前已較乾淨",
    status_need_admin: "需要管理員權限",
    status_no_area: "請先勾選清理區域",

    confirm_clean_title: "MemPure",
    confirm_clean_body: "確定要立即清理所選記憶體區域嗎？",
    warn_area_title: "風險提示 — MemPure",
    warn_standby_body: "啟用「待命清單*」會清空 Windows 預載的程式與檔案快取。\n\n可能導致切換軟體、開啟檔案或遊玩時出現短暫卡頓或掉幀，且此設定也會套用於自動清理。\n\n確定要啟用嗎？",
    warn_modified_body: "啟用「修改分頁清單*」會強制將記憶體中尚未寫回的分頁立即寫入磁碟。\n\n在高負載或自動清理時可能造成短暫寫入高峰與卡頓，長期頻繁觸發會略微增加 SSD 寫入量。\n\n確定要啟用嗎？",

    tab_general: "一般",
    tab_cleaning: "記憶體清理",
    tab_tray: "系統匣圖示",

    grp_options: "選項",
    opt_autostart: "開機自動啟動",
    opt_start_minimized: "最小化啟動（不顯示視窗）",
    opt_confirm_clean: "清理記憶體前手動確認",
    opt_skip_uac: "略過「使用者帳戶控制 (UAC)」提示",
    opt_skip_uac_hint: "透過工作排程器靜默取得管理員權限",
    grp_language: "語言 (Language)",
    opt_select_language: "選擇語言",
    lang_auto: "跟隨系統",

    grp_clean_areas: "要清理的記憶體區域",
    area_working_set: "工作集 (Working set)",
    area_system_cache: "系統檔案快取 (System file cache)",
    area_modified_page: "修改分頁清單* (Modified page list)",
    area_standby: "待命清單* (Standby list)",
    area_standby_low: "低優先權待命清單 (without priority)",
    area_modified_file: "修改檔案快取 (Modified file cache)",
    area_registry_cache: "登錄快取 (Registry cache, Win8.1+)",
    area_combine_lists: "合併記憶體清單 (Combine memory lists)",
    grp_auto_manage: "自動管理記憶體",
    opt_auto_threshold: "使用率達閾值時清理 (%)",
    opt_auto_interval: "每隔指定時間清理 (分鐘)",
    unit_minutes: "分鐘",

    grp_threshold_and_color: "閾值與外觀",
    opt_warn_threshold: "「警告等級」閾值與背景色",
    opt_danger_threshold: "「危險等級」閾值與背景色",
    opt_font: "字型",
    color_text: "文字色彩（右鍵恢復自動）",
    color_text_auto: "自動",
    grp_mouse_control: "滑鼠控制",
    opt_left_click: "左鍵單擊",
    opt_middle_click: "中鍵單擊",
    action_show_flyout: "開啟/隱藏面板",
    action_clean: "清理記憶體",
    action_none: "無動作",

    menu_clean: "清理記憶體...",
    menu_areas: "清理區域",
    menu_when_above: "清理門檻",
    menu_interval: "清理間隔",
    menu_disabled: "停用",
    menu_settings: "設定...",
    menu_elevate: "以管理員身分重啟",
    menu_exit: "結束",

    tip_physical: "實體記憶體",
    tip_virtual: "虛擬記憶體",
    tip_system_ws: "系統工作集",
};

pub const EN_US: Strings = Strings {
    app_name: "MemPure",
    btn_settings: "Settings",
    btn_reset: "Reset",
    btn_confirm: "Confirm",
    btn_cancel: "Cancel",
    badge_admin: "Admin",
    badge_standard: "Standard",

    label_physical: "Physical RAM",
    label_virtual: "Virtual Memory",
    label_system_ws: "System WS",
    label_processes: "Procs",
    btn_clean: "Clean Memory",
    btn_elevate_clean: "Restart as Admin to Clean",
    btn_cleaning: "Cleaning...",
    status_freed_prefix: "Freed",
    status_no_gain: "Already clean",
    status_need_admin: "Admin required",
    status_no_area: "Select a region first",

    confirm_clean_title: "MemPure",
    confirm_clean_body: "Clean the selected memory regions now?",
    warn_area_title: "Warning — MemPure",
    warn_standby_body: "Enabling \"Standby list*\" purges Windows cached app and file data.\n\nThis may cause brief stutters or frame drops when switching apps, opening files, or gaming, and also applies during automatic cleaning.\n\nAre you sure you want to enable it?",
    warn_modified_body: "Enabling \"Modified page list*\" forces dirty memory pages to flush to disk immediately.\n\nThis may cause brief disk write spikes and momentary stutters under load or during automatic cleaning, and slightly increases SSD wear over time.\n\nAre you sure you want to enable it?",

    tab_general: "General",
    tab_cleaning: "Memory Cleaning",
    tab_tray: "Tray Icon",

    grp_options: "Options",
    opt_autostart: "Load on system startup",
    opt_start_minimized: "Start minimized",
    opt_confirm_clean: "Ask confirmation before cleaning",
    opt_skip_uac: "Skip UAC prompt warning",
    opt_skip_uac_hint: "Silently elevate via Task Scheduler",
    grp_language: "Language",
    opt_select_language: "Display language",
    lang_auto: "System Default",

    grp_clean_areas: "Memory regions",
    area_working_set: "Working set",
    area_system_cache: "System file cache",
    area_modified_page: "Modified page list*",
    area_standby: "Standby list*",
    area_standby_low: "Standby list (without priority)",
    area_modified_file: "Modified file cache",
    area_registry_cache: "Registry cache (Win8.1+)",
    area_combine_lists: "Combine memory lists",
    grp_auto_manage: "Automatic memory management",
    opt_auto_threshold: "Clean when above (%)",
    opt_auto_interval: "Clean every (minutes)",
    unit_minutes: "min",

    grp_threshold_and_color: "Thresholds & Appearance",
    opt_warn_threshold: "Warning level & background",
    opt_danger_threshold: "Danger level & background",
    opt_font: "Font",
    color_text: "Text color (right-click: Auto)",
    color_text_auto: "Auto",
    grp_mouse_control: "Mouse control",
    opt_left_click: "Single click",
    opt_middle_click: "Middle click",
    action_show_flyout: "Show / Hide panel",
    action_clean: "Clean memory",
    action_none: "None",

    menu_clean: "Clean memory...",
    menu_areas: "Cleaning regions",
    menu_when_above: "Clean when above",
    menu_interval: "Clean every",
    menu_disabled: "Disabled",
    menu_settings: "Settings...",
    menu_elevate: "Restart as Administrator",
    menu_exit: "Exit",

    tip_physical: "Physical",
    tip_virtual: "Virtual",
    tip_system_ws: "System WS",
};

pub const JA_JP: Strings = Strings {
    app_name: "MemPure",
    btn_settings: "設定",
    btn_reset: "リセット",
    btn_confirm: "確認",
    btn_cancel: "キャンセル",
    badge_admin: "管理者",
    badge_standard: "標準",

    label_physical: "物理メモリ",
    label_virtual: "仮想メモリ",
    label_system_ws: "システムWS",
    label_processes: "プロセス",
    btn_clean: "メモリをクリーンアップ",
    btn_elevate_clean: "管理者として再起動し実行",
    btn_cleaning: "クリーンアップ中...",
    status_freed_prefix: "解放済み",
    status_no_gain: "すでに最適です",
    status_need_admin: "管理者権限が必要です",
    status_no_area: "領域を選択してください",

    confirm_clean_title: "MemPure",
    confirm_clean_body: "選択したメモリ領域を今すぐ解放しますか？",
    warn_area_title: "警告 — MemPure",
    warn_standby_body: "「スタンバイリスト*」を有効にすると、Windows が事前読込したキャッシュが消去されます。\n\nアプリの切替やゲーム中に一時的なカクつきが発生する可能性があり、自動クリーンにも適用されます。\n\n有効にしますか？",
    warn_modified_body: "「変更済みページリスト*」を有効にすると、未書込ページを直ちにディスクへフラッシュします。\n\n高負荷時に一時的なディスク書込負荷やカクつきが生じる場合があり、SSD 書込量がわずかに増える可能性があります。\n\n有効にしますか？",

    tab_general: "一般",
    tab_cleaning: "メモリ解放",
    tab_tray: "トレイアイコン",

    grp_options: "オプション",
    opt_autostart: "Windows 起動時に実行",
    opt_start_minimized: "最小化して起動",
    opt_confirm_clean: "解放前に確認を表示",
    opt_skip_uac: "UAC プロンプトをスキップ",
    opt_skip_uac_hint: "タスクスケジューラで自動昇格",
    grp_language: "言語 (Language)",
    opt_select_language: "表示言語",
    lang_auto: "システム既定",

    grp_clean_areas: "解放するメモリ領域",
    area_working_set: "ワーキングセット",
    area_system_cache: "システムファイルキャッシュ",
    area_modified_page: "変更済みページリスト*",
    area_standby: "スタンバイリスト*",
    area_standby_low: "低優先度スタンバイリスト",
    area_modified_file: "変更済みファイルキャッシュ",
    area_registry_cache: "レジストリキャッシュ (Win8.1+)",
    area_combine_lists: "メモリリストの結合",
    grp_auto_manage: "自動メモリ管理",
    opt_auto_threshold: "しきい値超過時に解放 (%)",
    opt_auto_interval: "指定間隔ごとに解放 (分)",
    unit_minutes: "分",

    grp_threshold_and_color: "しきい値と外観",
    opt_warn_threshold: "警告レベルとしきい値色",
    opt_danger_threshold: "危険レベルとしきい値色",
    opt_font: "フォント",
    color_text: "文字色 (右クリック: 自動)",
    color_text_auto: "自動",
    grp_mouse_control: "マウス操作",
    opt_left_click: "左クリック",
    opt_middle_click: "中クリック",
    action_show_flyout: "パネル表示/非表示",
    action_clean: "メモリを解放",
    action_none: "なし",

    menu_clean: "メモリを解放...",
    menu_areas: "解放領域",
    menu_when_above: "解放しきい値",
    menu_interval: "解放間隔",
    menu_disabled: "無効",
    menu_settings: "設定...",
    menu_elevate: "管理者として再起動",
    menu_exit: "終了",

    tip_physical: "物理メモリ",
    tip_virtual: "仮想メモリ",
    tip_system_ws: "システムWS",
};

pub const KO_KR: Strings = Strings {
    app_name: "MemPure",
    btn_settings: "설정",
    btn_reset: "초기화",
    btn_confirm: "확인",
    btn_cancel: "취소",
    badge_admin: "관리자",
    badge_standard: "표준",

    label_physical: "물리 메모리",
    label_virtual: "가상 메모리",
    label_system_ws: "시스템 WS",
    label_processes: "프로세스",
    btn_clean: "메모리 정리",
    btn_elevate_clean: "관리자로 다시 시작 및 정리",
    btn_cleaning: "정리 중...",
    status_freed_prefix: "확보됨",
    status_no_gain: "이미 최적화됨",
    status_need_admin: "관리자 권한 필요",
    status_no_area: "영역을 먼저 선택하세요",

    confirm_clean_title: "MemPure",
    confirm_clean_body: "선택한 메모리 영역을 지금 정리할까요?",
    warn_area_title: "경고 — MemPure",
    warn_standby_body: "'대기 목록*'을 활성화하면 Windows 캐시 데이터가 모두 비워집니다.\n\n앱 전환, 파일 열기, 게임 중 일시적인 끊김이 생길 수 있으며 자동 정리에도 동일하게 적용됩니다.\n\n계속 활성화할까요?",
    warn_modified_body: "'수정된 페이지 목록*'을 활성화하면 디스크에 기록되지 않은 페이지를 즉시 저장합니다.\n\n고부하 시 일시적인 디스크 쓰기 급증과 끊김이 생길 수 있으며 SSD 쓰기량이 약간 증가할 수 있습니다.\n\n계속 활성화할까요?",

    tab_general: "일반",
    tab_cleaning: "메모리 정리",
    tab_tray: "트레이 아이콘",

    grp_options: "옵션",
    opt_autostart: "Windows 시작 시 실행",
    opt_start_minimized: "최소화하여 시작",
    opt_confirm_clean: "정리 전 확인 창 표시",
    opt_skip_uac: "UAC 프롬프트 건너뛰기",
    opt_skip_uac_hint: "작업 스케줄러로 자동 권한 상승",
    grp_language: "언어 (Language)",
    opt_select_language: "표시 언어",
    lang_auto: "시스템 기본값",

    grp_clean_areas: "정리할 메모리 영역",
    area_working_set: "작업 집합 (Working set)",
    area_system_cache: "시스템 파일 캐시",
    area_modified_page: "수정된 페이지 목록*",
    area_standby: "대기 목록*",
    area_standby_low: "낮은 우선순위 대기 목록",
    area_modified_file: "수정된 파일 캐시",
    area_registry_cache: "레지스트리 캐시 (Win8.1+)",
    area_combine_lists: "메모리 목록 결합",
    grp_auto_manage: "자동 메모리 관리",
    opt_auto_threshold: "임계값 초과 시 정리 (%)",
    opt_auto_interval: "일정 간격마다 정리 (분)",
    unit_minutes: "분",

    grp_threshold_and_color: "임계값 및 모양",
    opt_warn_threshold: "경고 수준 및 배경색",
    opt_danger_threshold: "위험 수준 및 배경색",
    opt_font: "글꼴",
    color_text: "텍스트 색상 (우클릭: 자동)",
    color_text_auto: "자동",
    grp_mouse_control: "마우스 제어",
    opt_left_click: "왼쪽 클릭",
    opt_middle_click: "가운데 클릭",
    action_show_flyout: "패널 표시/숨기기",
    action_clean: "메모리 정리",
    action_none: "동작 없음",

    menu_clean: "메모리 정리...",
    menu_areas: "정리 영역",
    menu_when_above: "정리 임계값",
    menu_interval: "정리 간격",
    menu_disabled: "사용 안 함",
    menu_settings: "설정...",
    menu_elevate: "관리자 권한으로 다시 시작",
    menu_exit: "종료",

    tip_physical: "물리 메모리",
    tip_virtual: "가상 메모리",
    tip_system_ws: "시스템 WS",
};

pub const DE_DE: Strings = Strings {
    app_name: "MemPure",
    btn_settings: "Optionen",
    btn_reset: "Reset",
    btn_confirm: "OK",
    btn_cancel: "Abbrechen",
    badge_admin: "Admin",
    badge_standard: "Standard",

    label_physical: "Arbeitsspeicher",
    label_virtual: "Auslagerung",
    label_system_ws: "System-WS",
    label_processes: "Prozesse",
    btn_clean: "Speicher bereinigen",
    btn_elevate_clean: "Als Admin neu starten & bereinigen",
    btn_cleaning: "Bereinige...",
    status_freed_prefix: "Freigegeben:",
    status_no_gain: "Bereits sauber",
    status_need_admin: "Admin-Rechte nötig",
    status_no_area: "Bereich auswählen",

    confirm_clean_title: "MemPure",
    confirm_clean_body: "Ausgewählte Speicherbereiche jetzt bereinigen?",
    warn_area_title: "Warnung — MemPure",
    warn_standby_body: "„Standby-Liste*“ leert zwischengespeicherte App- und Dateidaten von Windows.\n\nDies kann beim Wechseln von Apps oder in Spielen kurzzeitig ruckeln und gilt auch für die automatische Bereinigung.\n\nWirklich aktivieren?",
    warn_modified_body: "„Geänderte Seiten*“ schreibt ungespeicherte Speicherseiten sofort auf den Datenträger.\n\nUnter Last können kurze Schreibspitzen auftreten und die SSD-Schreiblast steigt leicht an.\n\nWirklich aktivieren?",

    tab_general: "Allgemein",
    tab_cleaning: "Bereinigung",
    tab_tray: "Infobereich",

    grp_options: "Optionen",
    opt_autostart: "Mit Windows starten",
    opt_start_minimized: "Minimiert starten",
    opt_confirm_clean: "Vor Bereinigung bestätigen",
    opt_skip_uac: "UAC-Abfrage überspringen",
    opt_skip_uac_hint: "Per Aufgabenplanung leise erhöhen",
    grp_language: "Sprache (Language)",
    opt_select_language: "Anzeigesprache",
    lang_auto: "Systemstandard",

    grp_clean_areas: "Speicherbereiche",
    area_working_set: "Arbeitssatz (Working set)",
    area_system_cache: "Systemdateicache",
    area_modified_page: "Geänderte Seitenliste*",
    area_standby: "Standby-Liste*",
    area_standby_low: "Standby-Liste (niedrige Prio)",
    area_modified_file: "Geänderter Dateicache",
    area_registry_cache: "Registrierungs-Cache (Win8.1+)",
    area_combine_lists: "Speicherlisten kombinieren",
    grp_auto_manage: "Automatische Verwaltung",
    opt_auto_threshold: "Ab Schwellenwert bereinigen (%)",
    opt_auto_interval: "Regelmäßig bereinigen (Min.)",
    unit_minutes: "Min.",

    grp_threshold_and_color: "Schwellenwerte & Stil",
    opt_warn_threshold: "Warnstufe & Hintergrund",
    opt_danger_threshold: "Gefahrenstufe & Hintergrund",
    opt_font: "Schriftart",
    color_text: "Textfarbe (Rechtsklick: Auto)",
    color_text_auto: "Auto",
    grp_mouse_control: "Maussteuerung",
    opt_left_click: "Linksklick",
    opt_middle_click: "Mittelklick",
    action_show_flyout: "Panel ein/aus",
    action_clean: "Bereinigen",
    action_none: "Keine",

    menu_clean: "Speicher bereinigen...",
    menu_areas: "Bereiche",
    menu_when_above: "Schwelle",
    menu_interval: "Intervall",
    menu_disabled: "Aus",
    menu_settings: "Einstellungen...",
    menu_elevate: "Als Admin neu starten",
    menu_exit: "Beenden",

    tip_physical: "RAM",
    tip_virtual: "Auslagerung",
    tip_system_ws: "System-WS",
};

pub const RU_RU: Strings = Strings {
    app_name: "MemPure",
    btn_settings: "Настройки",
    btn_reset: "Сброс",
    btn_confirm: "ОК",
    btn_cancel: "Отмена",
    badge_admin: "Админ",
    badge_standard: "Обычн.",

    label_physical: "Физ. память",
    label_virtual: "Вирт. память",
    label_system_ws: "Системн. WS",
    label_processes: "Процессы",
    btn_clean: "Очистить память",
    btn_elevate_clean: "Перезапуск от админа и очистка",
    btn_cleaning: "Очистка...",
    status_freed_prefix: "Освобождено",
    status_no_gain: "Уже чисто",
    status_need_admin: "Нужны права админа",
    status_no_area: "Выберите области",

    confirm_clean_title: "MemPure",
    confirm_clean_body: "Очистить выбранные области памяти сейчас?",
    warn_area_title: "Внимание — MemPure",
    warn_standby_body: "«Список ожидания*» сбрасывает кэш приложений и файлов Windows.\n\nЭто может вызвать краткие рывки при переключении программ или в играх, а также действует при автоочистке.\n\nВключить?",
    warn_modified_body: "«Изменённые страницы*» принудительно сбрасывает грязные страницы на диск.\n\nПод нагрузкой возможны скачки записи и лёгкие задержки, что немного повышает износ SSD.\n\nВключить?",

    tab_general: "Общие",
    tab_cleaning: "Очистка",
    tab_tray: "Трей",

    grp_options: "Параметры",
    opt_autostart: "Автозапуск с Windows",
    opt_start_minimized: "Запускать свёрнутым",
    opt_confirm_clean: "Спрашивать перед очисткой",
    opt_skip_uac: "Пропускать запрос UAC",
    opt_skip_uac_hint: "Тихое повышение через планировщик",
    grp_language: "Язык (Language)",
    opt_select_language: "Язык интерфейса",
    lang_auto: "Как в системе",

    grp_clean_areas: "Области очистки",
    area_working_set: "Рабочий набор (Working set)",
    area_system_cache: "Системный файловый кэш",
    area_modified_page: "Список изменённых страниц*",
    area_standby: "Список ожидания*",
    area_standby_low: "Список ожидания (низк. приор.)",
    area_modified_file: "Кэш изменённых файлов",
    area_registry_cache: "Кэш реестра (Win8.1+)",
    area_combine_lists: "Объединить списки памяти",
    grp_auto_manage: "Автоуправление памятью",
    opt_auto_threshold: "Очищать выше порога (%)",
    opt_auto_interval: "Очищать каждые (мин)",
    unit_minutes: "мин",

    grp_threshold_and_color: "Пороги и вид",
    opt_warn_threshold: "Предупреждение и фон",
    opt_danger_threshold: "Опасный уровень и фон",
    opt_font: "Шрифт",
    color_text: "Цвет текста (ПКМ: авто)",
    color_text_auto: "Авто",
    grp_mouse_control: "Управление мышью",
    opt_left_click: "Левый клик",
    opt_middle_click: "Средний клик",
    action_show_flyout: "Открыть/скрыть панель",
    action_clean: "Очистить память",
    action_none: "Нет",

    menu_clean: "Очистить память...",
    menu_areas: "Области очистки",
    menu_when_above: "Порог очистки",
    menu_interval: "Интервал",
    menu_disabled: "Выкл",
    menu_settings: "Настройки...",
    menu_elevate: "Перезапуск от имени админа",
    menu_exit: "Выход",

    tip_physical: "ОЗУ",
    tip_virtual: "Вирт.",
    tip_system_ws: "Сист. WS",
};

pub fn resolve_language(language: Language) -> Language {
    match language {
        Language::Auto => {
            let lang_id = unsafe { GetUserDefaultUILanguage() };
            match lang_id {
                0x0404 | 0x0C04 | 0x1404 => Language::ZhTw,
                id if (id & 0x03FF) == 0x04 => Language::ZhCn,
                id if (id & 0x03FF) == 0x11 => Language::JaJp,
                id if (id & 0x03FF) == 0x12 => Language::KoKr,
                id if (id & 0x03FF) == 0x07 => Language::DeDe,
                id if (id & 0x03FF) == 0x19 => Language::RuRu,
                _ => Language::EnUs,
            }
        }
        other => other,
    }
}

pub fn language_native_name(lang: Language, s: &Strings) -> &'static str {
    match lang {
        Language::Auto => s.lang_auto,
        Language::ZhCn => "简体中文",
        Language::ZhTw => "繁體中文",
        Language::EnUs => "English",
        Language::JaJp => "日本語",
        Language::KoKr => "한국어",
        Language::DeDe => "Deutsch",
        Language::RuRu => "Русский",
    }
}

pub fn strings_for(language: Language) -> &'static Strings {
    match resolve_language(language) {
        Language::ZhCn => &ZH_CN,
        Language::ZhTw => &ZH_TW,
        Language::EnUs => &EN_US,
        Language::JaJp => &JA_JP,
        Language::KoKr => &KO_KR,
        Language::DeDe => &DE_DE,
        Language::RuRu => &RU_RU,
        Language::Auto => &EN_US,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_are_distinct_and_populated() {
        let langs = [
            Language::ZhCn,
            Language::ZhTw,
            Language::EnUs,
            Language::JaJp,
            Language::KoKr,
            Language::DeDe,
            Language::RuRu,
        ];
        let mut clean_labels = Vec::new();
        for lang in langs {
            let s = strings_for(lang);
            assert_eq!(s.app_name, "MemPure");
            assert!(!s.btn_clean.is_empty());
            assert!(!s.btn_cleaning.is_empty());
            assert!(!s.tab_cleaning.is_empty());
            assert!(!s.menu_areas.is_empty());
            assert!(!language_native_name(lang, s).is_empty());
            clean_labels.push(s.btn_clean);
        }
        // Confirm every language has its own distinct clean button label.
        for i in 0..clean_labels.len() {
            for j in (i + 1)..clean_labels.len() {
                assert_ne!(clean_labels[i], clean_labels[j]);
            }
        }
        let auto = strings_for(Language::Auto);
        assert_eq!(auto.app_name, "MemPure");
    }
}
