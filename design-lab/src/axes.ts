// Round definition. Each axis is one independent decision; the designer combines options across axes.
// Every axis carries one deliberately out-of-context ("wild") option to break anchoring on the first idea.
// To start the next round: read rounds/picks.jsonl, keep what was chosen, vary it, add a new wild option,
// and bump ROUND. See design-lab/README.md.

export const ROUND = 1;

export interface AxisOption {
  id: string;
  label: string;
  /** Where the idea comes from (another field, a product, a study). */
  origin: string;
  /** What to watch for when judging it. */
  note: string;
  wild?: boolean;
}

export interface Axis {
  id: string;
  label: string;
  question: string;
  options: AxisOption[];
}

export const AXES: Axis[] = [
  {
    id: "mark",
    label: "グループの印",
    question: "左に並ぶグループを、何で見分けるか",
    options: [
      { id: "place", label: "場所の輪郭", origin: "地図・建物の看板。人は場所で物を覚える", note: "枠なしの等角図。形の違いで見分けられるか" },
      { id: "word", label: "文字の印", origin: "駅のサイン（スイスの書体設計）", note: "名前の頭文字だけ。絵がなくても迷わないか" },
      { id: "lantern", label: "灯り", origin: "店の明かり、のれん", note: "誰かいる時だけ灯る丸い光", wild: true },
      { id: "constellation", label: "星座", origin: "星座（点と線で形を覚える）", note: "メンバーが星。今いる人の星だけ明るい", wild: true },
    ],
  },
  {
    id: "people",
    label: "人の表し方",
    question: "顔を使わずに、誰がいるかを伝える",
    options: [
      { id: "side", label: "横向きの全身", origin: "体と服で人を見分ける研究（Rice ほか 2013）", note: "視線が合わない。服の色で誰か分かるか" },
      { id: "back", label: "後ろ姿", origin: "ゲームの三人称カメラ", note: "同じ方向を向く＝一緒に入る側に見えるか" },
      { id: "swatch", label: "服の色の帯", origin: "競馬の勝負服、サッカーのユニフォーム", note: "体を描かず、その人の3色だけ" },
      { id: "name", label: "名前だけ", origin: "Slack の発言者表示、タイポグラフィ", note: "絵を一切使わない。最も静か" },
    ],
  },
  {
    id: "presence",
    label: "いる・いない",
    question: "誰かがいることを、どう知らせるか",
    options: [
      { id: "cockpit", label: "暗いコックピット", origin: "航空機: 正常時は何も光らない設計", note: "誰もいない時は何も出さない。いる時だけ出る" },
      { id: "always", label: "常に全員", origin: "Discord のボイスチャンネル", note: "いない人は薄く。全体が分かるが、うるさくないか" },
      { id: "breath", label: "呼吸", origin: "生き物の呼吸（ゆっくりした周期）", note: "人がいる場所がゆっくり息をする", wild: true },
    ],
  },
  {
    id: "space",
    label: "余白",
    question: "一画面に置く量と、間の広さ",
    options: [
      { id: "tight", label: "詰める", origin: "業務アプリ", note: "一度に多く見える" },
      { id: "standard", label: "標準", origin: "今の画面", note: "比較の基準" },
      { id: "generous", label: "広い", origin: "Google の検索画面", note: "置くものを減らし、間で整理する" },
      { id: "extreme", label: "極端に広い", origin: "美術館の展示", note: "主役一つだけが浮かぶ", wild: true },
    ],
  },
  {
    id: "surface",
    label: "地の色",
    question: "画面の下地と光",
    options: [
      { id: "ink", label: "墨（今）", origin: "Material の暗いテーマ", note: "緑がかった黒。明るさで高さを表す" },
      { id: "warm", label: "夜の焚き火", origin: "焚き火のまわり", note: "暖かい暗色。集まる場所の空気" },
      { id: "paper", label: "紙", origin: "Google の白い面", note: "明るい面に影で高さ" },
      { id: "daylight", label: "今の時刻の光", origin: "現実の空（物理に合わせる）", note: "昼は明るく、夕方は暖かく、夜は暗く", wild: true },
    ],
  },
  {
    id: "motion",
    label: "動き",
    question: "変化をどんな速さと曲線で見せるか",
    options: [
      { id: "quick", label: "速い", origin: "Linear（120ms・減速）", note: "待たされない。軽すぎないか" },
      { id: "material", label: "強調の減速", origin: "Material の emphasized（300ms）", note: "大きく動く物に重さが出るか" },
      { id: "spring", label: "ばね", origin: "物理のばね（質量と減衰）", note: "少し行き過ぎて戻る。手触りが出るか" },
      { id: "none", label: "動きなし", origin: "比較用", note: "動きが何を伝えていたかを確かめる" },
    ],
  },
  {
    id: "progress",
    label: "待ち時間",
    question: "「入る」を押してから遊べるまでを、どう見せるか",
    options: [
      { id: "fill", label: "ボタンが満ちる", origin: "水が注がれるコップ", note: "押した場所そのものが進む" },
      { id: "steps", label: "段階の言葉", origin: "空港の搭乗案内", note: "今何をしているかを一文で" },
      { id: "lights", label: "場所が灯っていく", origin: "開店前の店に明かりが点く", note: "場所の窓に順に灯りが入る", wild: true },
    ],
  },
];

export type Choices = Record<string, string>;

export function defaultChoices(): Choices {
  const start = Object.fromEntries(AXES.map((axis) => [axis.id, axis.options[0].id]));
  return { ...start, space: "standard" };
}
