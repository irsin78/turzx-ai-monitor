//! Screen text in each language.
//!
//! Hardware labels (CPU, GPU, VRAM, Network, Fans, ...) and the AI block headings stay in
//! English in every language, like on most hardware monitors; everything a person reads as a
//! sentence is translated here. Dates use chrono's locale data. Right-to-left scripts and
//! scripts that need complex shaping (Arabic, Hebrew, Hindi, Thai) are not supported.
//!
//! Placeholders: `{}` in a string is replaced by the value; `{d}` `{h}` `{m}` are days, hours
//! and minutes.

use std::sync::OnceLock;

use chrono::Locale;

use crate::config;

/// Which installed Windows font to prefer for text (the bundled Noto Sans KR covers Korean,
/// kana, Han, Cyrillic and Greek; HarmonyOS Sans and Segoe UI fill the gaps).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextFont {
    Noto,
    YuGothic,   // Japanese glyph forms
    YaHei,      // Simplified Chinese
    JhengHei,   // Traditional Chinese
}

pub struct Strings {
    pub code: &'static str,
    pub locale: Locale,
    pub font: TextFont,
    /// date line under the clock (chrono format)
    pub date: &'static str,
    /// calendar heading (chrono format) and whether it is set in letter-spaced capitals
    pub month: &'static str,
    pub month_caps: bool,
    /// format the calendar heading with English month names
    pub month_en: bool,
    /// calendar heading month names, where the locale's %B is the genitive (Russian, Polish)
    pub month_names: Option<[&'static str; 12]>,
    /// calendar column heads, Sunday first
    pub weekdays: [&'static str; 7],
    pub loading: &'static str,
    /// Build time of the weather snapshot in the off-time video.
    pub weather_as_of: &'static str,
    pub feels: &'static str,
    pub humidity: &'static str,
    pub low: &'static str,
    pub high: &'static str,
    pub rain: &'static str,
    pub tomorrow: &'static str,
    pub tomorrow_caps: bool,
    pub pm25: &'static str,
    pub pm10: &'static str,
    /// air quality: good, moderate, bad, very bad, hazardous, watch, warning
    pub air: [&'static str; 7],
    /// weather (see `weather_index`)
    pub weather: [&'static str; 16],
    /// time until a limit resets: days+hours, hours+minutes, minutes
    pub left: [&'static str; 3],
    pub refilled: &'static str,
    pub rate_limited: &'static str,
    pub rate_limited_soon: &'static str,
    /// lost login (said in the mascot's bubble, so short)
    pub signed_out: &'static str,
    pub failed: &'static str,
    /// default names of the two board fan channels and the GPU fan
    pub fans: [&'static str; 3],
    /// subtitles of the three standby screens
    pub standby: [&'static str; 3],
    /// movie video while the PC is off: "now showing", "opens {date}"
    pub movies: [&'static str; 2],
    /// release date in the movie video (chrono format)
    pub movie_date: &'static str,
    /// Claude Code / Codex status bubble: waiting for the user, done
    pub agent: [&'static str; 2],
}

/// Supported languages, in the order of `config.toml`'s comment.
pub const LANGUAGES: [&Strings; 16] = [&EN, &KO, &JA, &ZH_CN, &ZH_TW, &ES, &FR, &DE, &IT, &PT, &RU, &PL, &TR, &NL, &VI, &ID];

/// The language picked in the settings ("auto": the Windows locale).
pub fn get() -> &'static Strings {
    static S: OnceLock<&'static Strings> = OnceLock::new();
    S.get_or_init(|| {
        // TURZX_LANGUAGE overrides the settings (previews: `diag layout`)
        let want = std::env::var("TURZX_LANGUAGE").unwrap_or_else(|_| config::get().language.trim().to_string());
        let code = if want.is_empty() || want.eq_ignore_ascii_case("auto") { from_locale(&config::windows_locale()) } else { want };
        LANGUAGES.iter().copied().find(|s| s.code.eq_ignore_ascii_case(&code)).unwrap_or_else(|| {
            log::warn!("language {code:?} not supported; using English");
            &EN
        })
    })
}

/// Language code for a Windows locale name ("ko-KR" -> "ko", "zh-Hant-TW" -> "zh-TW").
fn from_locale(locale: &str) -> String {
    let lower = locale.to_ascii_lowercase();
    let lang = lower.split('-').next().unwrap_or("en");
    match lang {
        "zh" if ["-tw", "-hk", "-mo", "hant"].iter().any(|k| lower.contains(k)) => "zh-TW".into(),
        "zh" => "zh-CN".into(),
        "nb" | "nn" | "no" => "en".into(),
        other => other.into(),
    }
}

/// Index into `Strings::weather` for a WMO weather code.
pub fn weather_index(code: i64) -> Option<usize> {
    Some(match code {
        0 => 0,
        1 => 1,
        2 => 2,
        3 => 3,
        45 | 48 => 4,
        51 | 53 | 55 => 5,
        56 | 57 | 66 | 67 => 6,
        61 | 63 => 7,
        65 => 8,
        71 | 73 => 9,
        75 => 10,
        77 => 11,
        80 | 81 => 12,
        82 => 13,
        85 | 86 => 14,
        95 | 96 | 99 => 15,
        _ => return None,
    })
}

impl Strings {
    pub fn weather_label(&self, code: i64) -> &'static str {
        weather_index(code).map_or("-", |i| self.weather[i])
    }

    /// "2h 13m" style time until `secs` from now.
    pub fn time_left(&self, secs: i64) -> String {
        let s = secs.max(0);
        let (d, h, m) = (s / 86400, s % 86400 / 3600, s % 3600 / 60);
        let pat = if d > 0 { self.left[0] } else if h > 0 { self.left[1] } else { self.left[2] };
        pat.replace("{d}", &d.to_string()).replace("{h}", &h.to_string()).replace("{m}", &m.to_string())
    }
}

/// `pat` with its `{}` replaced by `v`.
pub fn fill(pat: &str, v: impl std::fmt::Display) -> String {
    pat.replacen("{}", &v.to_string(), 1)
}

pub static EN: Strings = Strings {
    code: "en",
    locale: Locale::en_US,
    font: TextFont::Noto,
    date: "%A, %B %-d, %Y",
    month: "%B",
    month_caps: true,
    month_en: true,
    month_names: None,
    weekdays: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    loading: "Loading weather…",
    weather_as_of: "As of {}",
    feels: "Feels {}",
    humidity: "Humidity {}%",
    low: "Low {}",
    high: "High {}",
    rain: "Rain {}%",
    tomorrow: "Tomorrow",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Good", "Fair", "Poor", "Very poor", "Hazardous", "Alert", "Warning"],
    weather: [
        "Clear", "Mostly clear", "Partly cloudy", "Overcast", "Fog", "Drizzle", "Freezing rain", "Rain", "Heavy rain", "Snow",
        "Heavy snow", "Snow grains", "Showers", "Heavy showers", "Snow showers", "Thunderstorm",
    ],
    left: ["{d}d {h}h", "{h}h {m}m", "{m}m"],
    refilled: "Reset · checking",
    rate_limited: "Rate limited · retry in {}",
    rate_limited_soon: "Rate limited · retrying soon",
    signed_out: "Sign in again",
    failed: "Failed ({})",
    fans: ["Radiator", "Pump", "GPU"],
    standby: ["Good night · see you soon", "See you later!", "Taking a short break"],
    movies: ["Now showing", "Opens {}"],
    movie_date: "%b %-d",
    agent: ["Waiting", "Done"],
};

pub static KO: Strings = Strings {
    code: "ko",
    locale: Locale::ko_KR,
    font: TextFont::Noto,
    date: "%Y. %m. %d   %A",
    month: "%B",
    month_caps: true,
    month_en: true,
    month_names: None,
    weekdays: ["일", "월", "화", "수", "목", "금", "토"],
    loading: "날씨 불러오는 중…",
    weather_as_of: "{} 기준",
    feels: "체감 {}",
    humidity: "습도 {}%",
    low: "최저 {}",
    high: "최고 {}",
    rain: "강수 {}%",
    tomorrow: "Tomorrow",
    tomorrow_caps: true,
    pm25: "초미세",
    pm10: "미세",
    air: ["좋음", "보통", "나쁨", "매우나쁨", "위험", "주의보", "경보"],
    weather: [
        "맑음", "대체로 맑음", "구름 조금", "흐림", "안개", "이슬비", "어는 비", "비", "강한 비", "눈", "많은 눈", "싸락눈", "소나기",
        "강한 소나기", "눈 소나기", "뇌우",
    ],
    left: ["{d}일 {h}시간", "{h}시간 {m}분", "{m}분"],
    refilled: "초기화됨 · 확인 중",
    rate_limited: "요청 제한 · {} 후 재시도",
    rate_limited_soon: "요청 제한 · 곧 재시도",
    signed_out: "재로그인 필요",
    failed: "조회 실패 ({})",
    fans: ["라디에이터", "펌프", "VGA"],
    standby: ["잘 자요 · 곧 다시 만나요", "다녀올게요!", "잠시 쉬는 중"],
    movies: ["상영 중", "{} 개봉"],
    movie_date: "%-m월 %-d일",
    agent: ["입력 대기", "완료"],
};

pub static JA: Strings = Strings {
    code: "ja",
    locale: Locale::ja_JP,
    font: TextFont::YuGothic,
    date: "%Y年%-m月%-d日 %A",
    month: "%-m月",
    month_caps: false,
    month_en: false,
    month_names: None,
    weekdays: ["日", "月", "火", "水", "木", "金", "土"],
    loading: "天気を取得中…",
    weather_as_of: "{} 時点",
    feels: "体感 {}",
    humidity: "湿度 {}%",
    low: "最低 {}",
    high: "最高 {}",
    rain: "降水 {}%",
    tomorrow: "明日",
    tomorrow_caps: false,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["良好", "普通", "悪い", "非常に悪い", "危険", "注意報", "警報"],
    weather: [
        "快晴", "晴れ", "晴れ時々曇り", "曇り", "霧", "霧雨", "着氷性の雨", "雨", "強い雨", "雪", "大雪", "霧雪", "にわか雨",
        "強いにわか雨", "にわか雪", "雷雨",
    ],
    left: ["{d}日{h}時間", "{h}時間{m}分", "{m}分"],
    refilled: "リセット · 確認中",
    rate_limited: "リクエスト制限 · {}後に再試行",
    rate_limited_soon: "リクエスト制限 · まもなく再試行",
    signed_out: "再ログインが必要",
    failed: "取得失敗 ({})",
    fans: ["ラジエーター", "ポンプ", "GPU"],
    standby: ["おやすみなさい · またね", "いってきます！", "ちょっと休憩中"],
    movies: ["上映中", "{} 公開"],
    movie_date: "%-m月%-d日",
    agent: ["入力待ち", "完了"],
};

pub static ZH_CN: Strings = Strings {
    code: "zh-CN",
    locale: Locale::zh_CN,
    font: TextFont::YaHei,
    date: "%Y年%-m月%-d日 %A",
    month: "%-m月",
    month_caps: false,
    month_en: false,
    month_names: None,
    weekdays: ["日", "一", "二", "三", "四", "五", "六"],
    loading: "正在获取天气…",
    weather_as_of: "截至 {}",
    feels: "体感 {}",
    humidity: "湿度 {}%",
    low: "最低 {}",
    high: "最高 {}",
    rain: "降水 {}%",
    tomorrow: "明天",
    tomorrow_caps: false,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["优", "良", "差", "很差", "危险", "预警", "警报"],
    weather: [
        "晴", "大部晴朗", "多云", "阴", "雾", "毛毛雨", "冻雨", "雨", "大雨", "雪", "大雪", "米雪", "阵雨", "强阵雨", "阵雪", "雷暴",
    ],
    left: ["{d}天{h}小时", "{h}小时{m}分", "{m}分钟"],
    refilled: "已重置 · 确认中",
    rate_limited: "请求受限 · {}后重试",
    rate_limited_soon: "请求受限 · 稍后重试",
    signed_out: "需要重新登录",
    failed: "获取失败 ({})",
    fans: ["冷排", "水泵", "显卡"],
    standby: ["晚安 · 回头见", "我出门啦！", "稍作休息"],
    movies: ["正在上映", "{} 上映"],
    movie_date: "%-m月%-d日",
    agent: ["等待输入", "完成"],
};

pub static ZH_TW: Strings = Strings {
    code: "zh-TW",
    locale: Locale::zh_TW,
    font: TextFont::JhengHei,
    date: "%Y年%-m月%-d日 %A",
    month: "%-m月",
    month_caps: false,
    month_en: false,
    month_names: None,
    weekdays: ["日", "一", "二", "三", "四", "五", "六"],
    loading: "正在取得天氣…",
    weather_as_of: "截至 {}",
    feels: "體感 {}",
    humidity: "濕度 {}%",
    low: "最低 {}",
    high: "最高 {}",
    rain: "降雨 {}%",
    tomorrow: "明天",
    tomorrow_caps: false,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["良好", "普通", "不良", "非常不良", "危險", "預警", "警報"],
    weather: [
        "晴", "大致晴朗", "多雲", "陰", "霧", "毛毛雨", "凍雨", "雨", "大雨", "雪", "大雪", "米雪", "陣雨", "強陣雨", "陣雪", "雷雨",
    ],
    left: ["{d}天{h}小時", "{h}小時{m}分", "{m}分鐘"],
    refilled: "已重置 · 確認中",
    rate_limited: "請求受限 · {}後重試",
    rate_limited_soon: "請求受限 · 稍後重試",
    signed_out: "需要重新登入",
    failed: "取得失敗 ({})",
    fans: ["水冷排", "水泵", "顯示卡"],
    standby: ["晚安 · 待會見", "我出門囉！", "稍作休息"],
    movies: ["上映中", "{} 上映"],
    movie_date: "%-m月%-d日",
    agent: ["等待輸入", "完成"],
};

pub static ES: Strings = Strings {
    code: "es",
    locale: Locale::es_ES,
    font: TextFont::Noto,
    date: "%A, %-d de %B de %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["Do", "Lu", "Ma", "Mi", "Ju", "Vi", "Sá"],
    loading: "Cargando el tiempo…",
    weather_as_of: "A las {}",
    feels: "Sensación {}",
    humidity: "Humedad {}%",
    low: "Mín {}",
    high: "Máx {}",
    rain: "Lluvia {}%",
    tomorrow: "Mañana",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Buena", "Regular", "Mala", "Muy mala", "Peligrosa", "Aviso", "Alerta"],
    weather: [
        "Despejado", "Poco nuboso", "Parcialmente nuboso", "Cubierto", "Niebla", "Llovizna", "Lluvia helada", "Lluvia",
        "Lluvia fuerte", "Nieve", "Nevada fuerte", "Cinarra", "Chubascos", "Chubascos fuertes", "Chubascos de nieve", "Tormenta",
    ],
    left: ["{d} d {h} h", "{h} h {m} min", "{m} min"],
    refilled: "Reiniciado · comprobando",
    rate_limited: "Límite alcanzado · reintento en {}",
    rate_limited_soon: "Límite alcanzado · reintento pronto",
    signed_out: "Inicia sesión de nuevo",
    failed: "Error ({})",
    fans: ["Radiador", "Bomba", "GPU"],
    standby: ["Buenas noches · hasta pronto", "¡Hasta luego!", "Tomando un descanso"],
    movies: ["En cines", "Estreno: {}"],
    movie_date: "%-d %b",
    agent: ["Esperando", "Listo"],
};

pub static FR: Strings = Strings {
    code: "fr",
    locale: Locale::fr_FR,
    font: TextFont::Noto,
    date: "%A %-d %B %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["Di", "Lu", "Ma", "Me", "Je", "Ve", "Sa"],
    loading: "Chargement de la météo…",
    weather_as_of: "À {}",
    feels: "Ressenti {}",
    humidity: "Humidité {}%",
    low: "Min {}",
    high: "Max {}",
    rain: "Pluie {}%",
    tomorrow: "Demain",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Bon", "Moyen", "Mauvais", "Très mauvais", "Dangereux", "Vigilance", "Alerte"],
    weather: [
        "Ciel dégagé", "Plutôt dégagé", "Éclaircies", "Couvert", "Brouillard", "Bruine", "Pluie verglaçante", "Pluie", "Forte pluie",
        "Neige", "Forte neige", "Neige en grains", "Averses", "Fortes averses", "Averses de neige", "Orage",
    ],
    left: ["{d} j {h} h", "{h} h {m} min", "{m} min"],
    refilled: "Réinitialisé · vérification",
    rate_limited: "Limite atteinte · nouvel essai dans {}",
    rate_limited_soon: "Limite atteinte · nouvel essai bientôt",
    signed_out: "Reconnexion requise",
    failed: "Échec ({})",
    fans: ["Radiateur", "Pompe", "GPU"],
    standby: ["Bonne nuit · à bientôt", "À plus tard !", "Petite pause"],
    movies: ["À l'affiche", "Sortie le {}"],
    movie_date: "%-d %B",
    agent: ["En attente", "Terminé"],
};

pub static DE: Strings = Strings {
    code: "de",
    locale: Locale::de_DE,
    font: TextFont::Noto,
    date: "%A, %-d. %B %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"],
    loading: "Wetter wird geladen…",
    weather_as_of: "Stand {}",
    feels: "Gefühlt {}",
    humidity: "Feuchte {}%",
    low: "Min {}",
    high: "Max {}",
    rain: "Regen {}%",
    tomorrow: "Morgen",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Gut", "Mäßig", "Schlecht", "Sehr schlecht", "Gefährlich", "Vorwarnung", "Warnung"],
    weather: [
        "Klar", "Überwiegend klar", "Teils bewölkt", "Bedeckt", "Nebel", "Nieselregen", "Gefrierender Regen", "Regen", "Starkregen",
        "Schnee", "Starker Schneefall", "Griesel", "Schauer", "Starke Schauer", "Schneeschauer", "Gewitter",
    ],
    left: ["{d} T {h} Std", "{h} Std {m} Min", "{m} Min"],
    refilled: "Zurückgesetzt · prüfe",
    rate_limited: "Ratenlimit · neuer Versuch in {}",
    rate_limited_soon: "Ratenlimit · gleich neuer Versuch",
    signed_out: "Neu anmelden",
    failed: "Fehler ({})",
    fans: ["Radiator", "Pumpe", "GPU"],
    standby: ["Gute Nacht · bis bald", "Bis später!", "Kurze Pause"],
    movies: ["Im Kino", "Ab {}"],
    movie_date: "%-d. %B",
    agent: ["Wartet", "Fertig"],
};

pub static IT: Strings = Strings {
    code: "it",
    locale: Locale::it_IT,
    font: TextFont::Noto,
    date: "%A %-d %B %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["Do", "Lu", "Ma", "Me", "Gi", "Ve", "Sa"],
    loading: "Caricamento meteo…",
    weather_as_of: "Alle {}",
    feels: "Percepita {}",
    humidity: "Umidità {}%",
    low: "Min {}",
    high: "Max {}",
    rain: "Pioggia {}%",
    tomorrow: "Domani",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Buona", "Discreta", "Scarsa", "Molto scarsa", "Pericolosa", "Attenzione", "Allerta"],
    weather: [
        "Sereno", "Poco nuvoloso", "Parz. nuvoloso", "Coperto", "Nebbia", "Pioggerella", "Pioggia gelata", "Pioggia", "Pioggia forte",
        "Neve", "Neve forte", "Neve granulosa", "Rovesci", "Rovesci forti", "Rovesci di neve", "Temporale",
    ],
    left: ["{d} g {h} h", "{h} h {m} min", "{m} min"],
    refilled: "Azzerato · verifica",
    rate_limited: "Limite raggiunto · riprovo tra {}",
    rate_limited_soon: "Limite raggiunto · riprovo a breve",
    signed_out: "Accedi di nuovo",
    failed: "Errore ({})",
    fans: ["Radiatore", "Pompa", "GPU"],
    standby: ["Buonanotte · a presto", "A dopo!", "Una piccola pausa"],
    movies: ["Al cinema", "Dal {}"],
    movie_date: "%-d %B",
    agent: ["In attesa", "Fatto"],
};

pub static PT: Strings = Strings {
    code: "pt",
    locale: Locale::pt_BR,
    font: TextFont::Noto,
    date: "%A, %-d de %B de %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["Do", "Se", "Te", "Qu", "Qu", "Se", "Sá"],
    loading: "Carregando o clima…",
    weather_as_of: "Às {}",
    feels: "Sensação {}",
    humidity: "Umidade {}%",
    low: "Mín {}",
    high: "Máx {}",
    rain: "Chuva {}%",
    tomorrow: "Amanhã",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Boa", "Moderada", "Ruim", "Muito ruim", "Perigosa", "Atenção", "Alerta"],
    weather: [
        "Céu limpo", "Predomínio de sol", "Parcialmente nublado", "Nublado", "Nevoeiro", "Garoa", "Chuva congelante", "Chuva",
        "Chuva forte", "Neve", "Neve forte", "Grãos de neve", "Pancadas", "Pancadas fortes", "Pancadas de neve", "Trovoada",
    ],
    left: ["{d} d {h} h", "{h} h {m} min", "{m} min"],
    refilled: "Reiniciado · verificando",
    rate_limited: "Limite atingido · nova tentativa em {}",
    rate_limited_soon: "Limite atingido · nova tentativa em breve",
    signed_out: "Entre novamente",
    failed: "Falha ({})",
    fans: ["Radiador", "Bomba", "GPU"],
    standby: ["Boa noite · até logo", "Até mais!", "Fazendo uma pausa"],
    movies: ["Em cartaz", "Estreia: {}"],
    movie_date: "%-d %b",
    agent: ["Aguardando", "Pronto"],
};

pub static RU: Strings = Strings {
    code: "ru",
    locale: Locale::ru_RU,
    font: TextFont::Noto,
    date: "%A, %-d %B %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: Some(["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"]),
    weekdays: ["Вс", "Пн", "Вт", "Ср", "Чт", "Пт", "Сб"],
    loading: "Загрузка погоды…",
    weather_as_of: "На {}",
    feels: "Ощущается {}",
    humidity: "Влажность {}%",
    low: "Мин {}",
    high: "Макс {}",
    rain: "Осадки {}%",
    tomorrow: "Завтра",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Хорошо", "Умеренно", "Плохо", "Очень плохо", "Опасно", "Внимание", "Тревога"],
    weather: [
        "Ясно", "Малооблачно", "Переменная облачность", "Пасмурно", "Туман", "Морось", "Ледяной дождь", "Дождь", "Сильный дождь",
        "Снег", "Сильный снег", "Снежная крупа", "Ливень", "Сильный ливень", "Снегопад", "Гроза",
    ],
    left: ["{d} д {h} ч", "{h} ч {m} мин", "{m} мин"],
    refilled: "Сброшено · проверка",
    rate_limited: "Лимит запросов · повтор через {}",
    rate_limited_soon: "Лимит запросов · скоро повтор",
    signed_out: "Войдите снова",
    failed: "Ошибка ({})",
    fans: ["Радиатор", "Помпа", "GPU"],
    standby: ["Спокойной ночи · до встречи", "До скорого!", "Небольшой перерыв"],
    movies: ["Уже в кино", "Премьера: {}"],
    movie_date: "%-d %B",
    agent: ["Ждёт ответа", "Готово"],
};

pub static PL: Strings = Strings {
    code: "pl",
    locale: Locale::pl_PL,
    font: TextFont::Noto,
    date: "%A, %-d %B %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: Some([
        "Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień",
    ]),
    weekdays: ["Nd", "Pn", "Wt", "Śr", "Cz", "Pt", "So"],
    loading: "Wczytywanie pogody…",
    weather_as_of: "Stan na {}",
    feels: "Odczuwalna {}",
    humidity: "Wilgotność {}%",
    low: "Min {}",
    high: "Maks {}",
    rain: "Opady {}%",
    tomorrow: "Jutro",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Dobra", "Umiarkowana", "Zła", "Bardzo zła", "Niebezpieczna", "Ostrzeżenie", "Alarm"],
    weather: [
        "Bezchmurnie", "Przeważnie pogodnie", "Częściowe zachmurzenie", "Pochmurno", "Mgła", "Mżawka", "Marznący deszcz", "Deszcz",
        "Ulewa", "Śnieg", "Intensywny śnieg", "Krupa śnieżna", "Przelotne opady", "Silne opady", "Przelotny śnieg", "Burza",
    ],
    left: ["{d} d {h} h", "{h} h {m} min", "{m} min"],
    refilled: "Odnowiono · sprawdzanie",
    rate_limited: "Limit zapytań · ponowienie za {}",
    rate_limited_soon: "Limit zapytań · zaraz ponowienie",
    signed_out: "Zaloguj się ponownie",
    failed: "Błąd ({})",
    fans: ["Chłodnica", "Pompa", "GPU"],
    standby: ["Dobranoc · do zobaczenia", "Na razie!", "Krótka przerwa"],
    movies: ["W kinach", "Premiera: {}"],
    movie_date: "%-d %B",
    agent: ["Czeka", "Gotowe"],
};

pub static TR: Strings = Strings {
    code: "tr",
    locale: Locale::tr_TR,
    font: TextFont::Noto,
    date: "%-d %B %Y %A",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["Pz", "Pt", "Sa", "Ça", "Pe", "Cu", "Ct"],
    loading: "Hava durumu yükleniyor…",
    weather_as_of: "{} itibarıyla",
    feels: "Hissedilen {}",
    humidity: "Nem %{}",
    low: "En düşük {}",
    high: "En yüksek {}",
    rain: "Yağış %{}",
    tomorrow: "Yarın",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["İyi", "Orta", "Kötü", "Çok kötü", "Tehlikeli", "Uyarı", "Alarm"],
    weather: [
        "Açık", "Çoğunlukla açık", "Parçalı bulutlu", "Kapalı", "Sis", "Çisenti", "Dondurucu yağmur", "Yağmur", "Kuvvetli yağmur",
        "Kar", "Yoğun kar", "Kar taneleri", "Sağanak", "Kuvvetli sağanak", "Kar sağanağı", "Fırtına",
    ],
    left: ["{d} g {h} sa", "{h} sa {m} dk", "{m} dk"],
    refilled: "Sıfırlandı · kontrol ediliyor",
    rate_limited: "İstek sınırı · {} sonra tekrar",
    rate_limited_soon: "İstek sınırı · birazdan tekrar",
    signed_out: "Yeniden giriş yapın",
    failed: "Hata ({})",
    fans: ["Radyatör", "Pompa", "GPU"],
    standby: ["İyi geceler · görüşürüz", "Sonra görüşürüz!", "Kısa bir mola"],
    movies: ["Vizyonda", "{} vizyonda"],
    movie_date: "%-d %B",
    agent: ["Bekliyor", "Bitti"],
};

pub static NL: Strings = Strings {
    code: "nl",
    locale: Locale::nl_NL,
    font: TextFont::Noto,
    date: "%A %-d %B %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["Zo", "Ma", "Di", "Wo", "Do", "Vr", "Za"],
    loading: "Weer laden…",
    weather_as_of: "Stand om {}",
    feels: "Voelt als {}",
    humidity: "Vocht {}%",
    low: "Min {}",
    high: "Max {}",
    rain: "Regen {}%",
    tomorrow: "Morgen",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Goed", "Matig", "Slecht", "Zeer slecht", "Gevaarlijk", "Waarschuwing", "Alarm"],
    weather: [
        "Helder", "Overwegend helder", "Half bewolkt", "Bewolkt", "Mist", "Motregen", "IJzel", "Regen", "Zware regen", "Sneeuw",
        "Zware sneeuw", "Korrelsneeuw", "Buien", "Zware buien", "Sneeuwbuien", "Onweer",
    ],
    left: ["{d} d {h} u", "{h} u {m} min", "{m} min"],
    refilled: "Gereset · controleren",
    rate_limited: "Limiet bereikt · opnieuw over {}",
    rate_limited_soon: "Limiet bereikt · zo opnieuw",
    signed_out: "Opnieuw inloggen",
    failed: "Mislukt ({})",
    fans: ["Radiator", "Pomp", "GPU"],
    standby: ["Welterusten · tot snel", "Tot later!", "Even pauze"],
    movies: ["Nu in de bioscoop", "Vanaf {}"],
    movie_date: "%-d %B",
    agent: ["Wacht", "Klaar"],
};

pub static VI: Strings = Strings {
    code: "vi",
    locale: Locale::vi_VN,
    font: TextFont::Noto,
    date: "%A, %-d/%-m/%Y",
    month: "Tháng %-m",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["CN", "T2", "T3", "T4", "T5", "T6", "T7"],
    loading: "Đang tải thời tiết…",
    weather_as_of: "Lúc {}",
    feels: "Cảm giác {}",
    humidity: "Độ ẩm {}%",
    low: "Thấp {}",
    high: "Cao {}",
    rain: "Mưa {}%",
    tomorrow: "Ngày mai",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Tốt", "Trung bình", "Kém", "Xấu", "Nguy hại", "Cảnh báo", "Báo động"],
    weather: [
        "Trời quang", "Ít mây", "Mây rải rác", "Nhiều mây", "Sương mù", "Mưa phùn", "Mưa băng", "Mưa", "Mưa to", "Tuyết", "Tuyết dày",
        "Mưa tuyết hạt", "Mưa rào", "Mưa rào mạnh", "Mưa tuyết rào", "Dông",
    ],
    left: ["{d} ngày {h} giờ", "{h} giờ {m} phút", "{m} phút"],
    refilled: "Đã đặt lại · đang kiểm tra",
    rate_limited: "Giới hạn yêu cầu · thử lại sau {}",
    rate_limited_soon: "Giới hạn yêu cầu · sắp thử lại",
    signed_out: "Cần đăng nhập lại",
    failed: "Lỗi ({})",
    fans: ["Tản nhiệt", "Bơm", "GPU"],
    standby: ["Chúc ngủ ngon · hẹn gặp lại", "Hẹn gặp lại!", "Nghỉ một chút"],
    movies: ["Đang chiếu", "Khởi chiếu {}"],
    movie_date: "%-d/%-m",
    agent: ["Đang chờ", "Xong"],
};

pub static ID: Strings = Strings {
    code: "id",
    locale: Locale::id_ID,
    font: TextFont::Noto,
    date: "%A, %-d %B %Y",
    month: "%B",
    month_caps: true,
    month_en: false,
    month_names: None,
    weekdays: ["Mg", "Sn", "Sl", "Rb", "Km", "Jm", "Sb"],
    loading: "Memuat cuaca…",
    weather_as_of: "Per {}",
    feels: "Terasa {}",
    humidity: "Lembap {}%",
    low: "Min {}",
    high: "Maks {}",
    rain: "Hujan {}%",
    tomorrow: "Besok",
    tomorrow_caps: true,
    pm25: "PM2.5",
    pm10: "PM10",
    air: ["Baik", "Sedang", "Buruk", "Sangat buruk", "Berbahaya", "Waspada", "Siaga"],
    weather: [
        "Cerah", "Cerah berawan", "Berawan sebagian", "Mendung", "Kabut", "Gerimis", "Hujan beku", "Hujan", "Hujan lebat", "Salju",
        "Salju lebat", "Butiran salju", "Hujan lokal", "Hujan lokal lebat", "Salju lokal", "Badai petir",
    ],
    left: ["{d} h {h} j", "{h} j {m} m", "{m} m"],
    refilled: "Direset · memeriksa",
    rate_limited: "Batas permintaan · coba lagi dalam {}",
    rate_limited_soon: "Batas permintaan · segera coba lagi",
    signed_out: "Masuk lagi",
    failed: "Gagal ({})",
    fans: ["Radiator", "Pompa", "GPU"],
    standby: ["Selamat malam · sampai jumpa", "Sampai nanti!", "Istirahat sebentar"],
    movies: ["Sedang tayang", "Tayang {}"],
    movie_date: "%-d %B",
    agent: ["Menunggu", "Selesai"],
};

/// Localized Windows panel notifications (title is the product name in every language).
pub fn panel_notification(event: crate::notify::Event) -> (&'static str, String) {
    panel_notification_for(get().code, event)
}

fn panel_notification_for(code: &str, event: crate::notify::Event) -> (&'static str, String) {
    use crate::notify::Event;
    let text = match code {
        "en" => ["The panel connection keeps dropping briefly ({} times in the last hour). Check the USB cable and port.", "The panel is still disconnected. Check the USB cable and port.", "No panel found after one minute. Check the USB cable and port.", "Slow USB connection. Replug the panel or try another cable or port.", "The panel is back at normal USB speed.", "Panel disconnected."],
        "ko" => ["패널 연결이 순간적으로 자주 끊깁니다(최근 1시간 {}회). USB 케이블과 포트를 확인하세요.", "패널이 30초 넘게 연결되지 않습니다. USB 케이블과 포트를 확인하세요.", "시작 후 1분 동안 패널을 찾지 못했습니다. USB 케이블과 포트를 확인하세요.", "USB 연결 속도가 느립니다. 패널을 다시 꽂거나 다른 케이블·포트를 사용해 보세요.", "패널이 정상 USB 속도로 다시 연결되었습니다.", "패널 연결이 끊겼습니다."],
        "ja" => ["パネルの接続が頻繁に一時切断されます（過去1時間に{}回）。USBケーブルとポートを確認してください。", "パネルがまだ接続されません。USBケーブルとポートを確認してください。", "起動から1分経ってもパネルが見つかりません。USBケーブルとポートを確認してください。", "USB接続が低速です。挿し直すか、別のケーブルやポートをお試しください。", "パネルが通常のUSB速度で再接続されました。", "パネルが切断されました。"],
        "zh-CN" => ["面板连接频繁短暂中断（最近1小时{}次）。请检查USB线缆和端口。", "面板仍未连接。请检查USB线缆和端口。", "启动一分钟后仍未找到面板。请检查USB线缆和端口。", "USB连接速度较慢。请重新插拔或尝试其他线缆或端口。", "面板已恢复正常USB速度。", "面板已断开。"],
        "zh-TW" => ["面板連線頻繁短暫中斷（最近1小時{}次）。請檢查USB線材與連接埠。", "面板仍未連線。請檢查USB線材與連接埠。", "啟動一分鐘後仍未找到面板。請檢查USB線材與連接埠。", "USB連線速度較慢。請重新插拔或嘗試其他線材或連接埠。", "面板已恢復正常USB速度。", "面板已中斷連線。"],
        "es" => ["La conexión del panel se corta brevemente con frecuencia ({} veces en la última hora). Revisa el cable y el puerto USB.", "El panel sigue desconectado. Revisa el cable y el puerto USB.", "No se encontró el panel tras un minuto. Revisa el cable y el puerto USB.", "Conexión USB lenta. Reconecta el panel o prueba otro cable o puerto.", "El panel vuelve a funcionar a la velocidad USB normal.", "Panel desconectado."],
        "fr" => ["La connexion du panneau se coupe brièvement et souvent ({} fois en une heure). Vérifiez le câble et le port USB.", "Le panneau reste déconnecté. Vérifiez le câble et le port USB.", "Aucun panneau détecté après une minute. Vérifiez le câble et le port USB.", "Connexion USB lente. Rebranchez le panneau ou essayez un autre câble ou port.", "Le panneau est reconnecté à une vitesse USB normale.", "Panneau déconnecté."],
        "de" => ["Die Panel-Verbindung bricht häufig kurz ab ({} Mal in der letzten Stunde). USB-Kabel und Anschluss prüfen.", "Das Panel ist weiterhin getrennt. USB-Kabel und Anschluss prüfen.", "Nach einer Minute kein Panel gefunden. USB-Kabel und Anschluss prüfen.", "Langsame USB-Verbindung. Panel neu anschließen oder anderes Kabel bzw. anderen Anschluss versuchen.", "Das Panel ist wieder mit normaler USB-Geschwindigkeit verbunden.", "Panel getrennt."],
        "it" => ["La connessione del pannello si interrompe spesso per un attimo ({} volte nell’ultima ora). Controlla il cavo e la porta USB.", "Il pannello è ancora scollegato. Controlla il cavo e la porta USB.", "Nessun pannello trovato dopo un minuto. Controlla il cavo e la porta USB.", "Connessione USB lenta. Ricollega il pannello o prova un altro cavo o porta.", "Il pannello è tornato alla normale velocità USB.", "Pannello scollegato."],
        "pt" => ["A conexão do painel cai brevemente com frequência ({} vezes na última hora). Verifique o cabo e a porta USB.", "O painel continua desconectado. Verifique o cabo e a porta USB.", "Painel não encontrado após um minuto. Verifique o cabo e a porta USB.", "Conexão USB lenta. Reconecte o painel ou tente outro cabo ou porta.", "O painel voltou à velocidade USB normal.", "Painel desconectado."],
        "ru" => ["Связь с панелью часто ненадолго пропадает ({} раз за последний час). Проверьте USB-кабель и порт.", "Панель всё ещё отключена. Проверьте USB-кабель и порт.", "Панель не найдена через минуту после запуска. Проверьте USB-кабель и порт.", "Медленное USB-соединение. Подключите панель заново или смените кабель либо порт.", "Панель снова подключена с нормальной скоростью USB.", "Панель отключена."],
        "pl" => ["Połączenie panelu często na chwilę zanika ({} razy w ostatniej godzinie). Sprawdź kabel i port USB.", "Panel nadal jest odłączony. Sprawdź kabel i port USB.", "Nie znaleziono panelu po minucie. Sprawdź kabel i port USB.", "Wolne połączenie USB. Podłącz panel ponownie lub spróbuj innego kabla lub portu.", "Panel znów działa z normalną prędkością USB.", "Panel odłączony."],
        "tr" => ["Panel bağlantısı sık sık kısa süreli kesiliyor (son saatte {} kez). USB kablosunu ve bağlantı noktasını kontrol edin.", "Panel hâlâ bağlı değil. USB kablosunu ve bağlantı noktasını kontrol edin.", "Bir dakika sonra panel bulunamadı. USB kablosunu ve bağlantı noktasını kontrol edin.", "Yavaş USB bağlantısı. Paneli yeniden takın veya başka kablo ya da bağlantı noktası deneyin.", "Panel normal USB hızında yeniden bağlandı.", "Panel bağlantısı kesildi."],
        "nl" => ["De paneelverbinding valt vaak kort weg ({} keer in het afgelopen uur). Controleer de USB-kabel en poort.", "Het paneel is nog losgekoppeld. Controleer de USB-kabel en poort.", "Na een minuut geen paneel gevonden. Controleer de USB-kabel en poort.", "Trage USB-verbinding. Sluit het paneel opnieuw aan of probeer een andere kabel of poort.", "Het paneel is weer verbonden met normale USB-snelheid.", "Paneel losgekoppeld."],
        "vi" => ["Kết nối màn hình thường xuyên ngắt trong chốc lát ({} lần trong giờ qua). Hãy kiểm tra cáp và cổng USB.", "Màn hình vẫn chưa kết nối. Hãy kiểm tra cáp và cổng USB.", "Không tìm thấy màn hình sau một phút. Hãy kiểm tra cáp và cổng USB.", "Kết nối USB chậm. Hãy cắm lại hoặc thử cáp hay cổng khác.", "Màn hình đã kết nối lại với tốc độ USB bình thường.", "Màn hình đã ngắt kết nối."],
        "id" => ["Koneksi panel sering terputus sesaat ({} kali dalam satu jam terakhir). Periksa kabel dan port USB.", "Panel masih terputus. Periksa kabel dan port USB.", "Panel tidak ditemukan setelah satu menit. Periksa kabel dan port USB.", "Koneksi USB lambat. Sambungkan ulang panel atau coba kabel atau port lain.", "Panel tersambung kembali dengan kecepatan USB normal.", "Panel terputus."],
        _ => unreachable!("supported language"),
    };
    let body = match event {
        Event::Lost => text[5].into(),
        Event::Repeated(count) => text[0].replace("{}", &count.to_string()),
        Event::StillGone => text[1].into(),
        Event::NotFound => text[2].into(),
        Event::Slow => text[3].into(),
        Event::Recovery => text[4].into(),
    };
    ("TURZX AI Monitor", body)
}

#[cfg(test)]
mod panel_notification_tests {
    use super::*;
    use crate::notify::Event;

    #[test]
    fn repeated_drop_count_and_balloon_limits_in_every_language() {
        assert_eq!(panel_notification_for("ko", Event::Lost).1, "패널 연결이 끊겼습니다.");
        assert_eq!(panel_notification_for("en", Event::Lost).1, "Panel disconnected.");
        assert_eq!(panel_notification_for("ko", Event::Repeated(3)).1,
            "패널 연결이 순간적으로 자주 끊깁니다(최근 1시간 3회). USB 케이블과 포트를 확인하세요.");
        for language in LANGUAGES {
            let single = panel_notification_for(language.code, Event::Lost).1;
            let multiple = panel_notification_for(language.code, Event::Repeated(3)).1;
            assert!(!single.chars().any(|c| c.is_ascii_digit()), "{}", language.code);
            assert!(multiple.contains('3'), "{}", language.code);
            for event in [Event::Lost, Event::Repeated(u32::MAX), Event::StillGone, Event::NotFound, Event::Slow, Event::Recovery] {
                let (title, body) = panel_notification_for(language.code, event);
                assert!(title.encode_utf16().count() <= 63, "{}", language.code);
                assert!(body.encode_utf16().count() <= 255, "{}", language.code);
                assert!(!body.contains("{}"), "{}", language.code);
            }
        }
    }
}
