export const languages = {
  ja: {
    locale:"ja_JP", face:"Noto Sans JP Thin", file:"latin",
    title:"ワールドへの招待", from:"からの招待", ticket:"搭乗券", destination:"搭乗券番号",
    open:"Airplane で開く", help:"開かない場合は、このページのURLをAirplaneのホームに貼り付けてください。",
    invalid:"招待リンクが不完全です。招待者に確認してください。"
  },
  en: {
    locale:"en_US", face:"Google Sans Flex", file:"google",
    title:"World invitation", from:"A ticket from", ticket:"Boarding pass", destination:"Ticket number",
    open:"Open in Airplane", help:"If the app does not open, paste this URL into Airplane Home.",
    invalid:"Incomplete invitation. Ask the host for the full link."
  }
};
export type Language = keyof typeof languages;
export function isLanguage(value: string): value is Language {
  return Object.hasOwn(languages, value);
}
export const defaultLanguage="ja";
export const escapeText=(s:string)=>s.replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;").replaceAll('"',"&quot;");
export function describe({lang,from}: {lang:Language;from:string}){
  const text=languages[lang];
  if(!from)return text.title;
  return lang==="ja"?from+" "+text.from:text.from+" "+from;
}
