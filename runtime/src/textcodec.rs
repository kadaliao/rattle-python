// Text from bytes, and back

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// The characters of the bytes from 128 on, U+FFFD for a byte that means nothing
static TABLES: &[(&str, &str)] = &[
    ("cp1250", "€�‚�„…†‡�‰Š‹ŚŤŽŹ�‘’“”•–—�™š›śťžź\u{a0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{ad}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙"),
    ("cp1251", "ЂЃ‚ѓ„…†‡€‰Љ‹ЊЌЋЏђ‘’“”•–—�™љ›њќћџ\u{a0}ЎўЈ¤Ґ¦§Ё©Є«¬\u{ad}®Ї°±Ііґµ¶·ё№є»јЅѕїАБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмнопрстуфхцчшщъыьэюя"),
    ("cp1252", "€�‚ƒ„…†‡ˆ‰Š‹Œ�Ž��‘’“”•–—˜™š›œ�žŸ\u{a0}¡¢£¤¥¦§¨©ª«¬\u{ad}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ"),
    ("cp1253", "€�‚ƒ„…†‡�‰�‹�����‘’“”•–—�™�›����\u{a0}΅Ά£¤¥¦§¨©�«¬\u{ad}®―°±²³΄µ¶·ΈΉΊ»Ό½ΎΏΐΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡ�ΣΤΥΦΧΨΩΪΫάέήίΰαβγδεζηθικλμνξοπρςστυφχψωϊϋόύώ�"),
    ("cp1254", "€�‚ƒ„…†‡ˆ‰Š‹Œ����‘’“”•–—˜™š›œ��Ÿ\u{a0}¡¢£¤¥¦§¨©ª«¬\u{ad}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏĞÑÒÓÔÕÖ×ØÙÚÛÜİŞßàáâãäåæçèéêëìíîïğñòóôõö÷øùúûüışÿ"),
    ("cp1255", "€�‚ƒ„…†‡ˆ‰�‹�����‘’“”•–—˜™�›����\u{a0}¡¢£₪¥¦§¨©×«¬\u{ad}®¯°±²³´µ¶·¸¹÷»¼½¾¿\u{5b0}\u{5b1}\u{5b2}\u{5b3}\u{5b4}\u{5b5}\u{5b6}\u{5b7}\u{5b8}\u{5b9}�\u{5bb}\u{5bc}\u{5bd}\u{5be}\u{5bf}\u{5c0}\u{5c1}\u{5c2}\u{5c3}\u{5f0}\u{5f1}\u{5f2}\u{5f3}\u{5f4}�������\u{5d0}\u{5d1}\u{5d2}\u{5d3}\u{5d4}\u{5d5}\u{5d6}\u{5d7}\u{5d8}\u{5d9}\u{5da}\u{5db}\u{5dc}\u{5dd}\u{5de}\u{5df}\u{5e0}\u{5e1}\u{5e2}\u{5e3}\u{5e4}\u{5e5}\u{5e6}\u{5e7}\u{5e8}\u{5e9}\u{5ea}��\u{200e}\u{200f}�"),
    ("cp1256", "€\u{67e}‚ƒ„…†‡ˆ‰\u{679}‹Œ\u{686}\u{698}\u{688}\u{6af}‘’“”•–—\u{6a9}™\u{691}›œ\u{200c}\u{200d}\u{6ba}\u{a0}\u{60c}¢£¤¥¦§¨©\u{6be}«¬\u{ad}®¯°±²³´µ¶·¸¹\u{61b}»¼½¾\u{61f}\u{6c1}\u{621}\u{622}\u{623}\u{624}\u{625}\u{626}\u{627}\u{628}\u{629}\u{62a}\u{62b}\u{62c}\u{62d}\u{62e}\u{62f}\u{630}\u{631}\u{632}\u{633}\u{634}\u{635}\u{636}×\u{637}\u{638}\u{639}\u{63a}\u{640}\u{641}\u{642}\u{643}à\u{644}â\u{645}\u{646}\u{647}\u{648}çèéêë\u{649}\u{64a}îï\u{64b}\u{64c}\u{64d}\u{64e}ô\u{64f}\u{650}÷\u{651}ù\u{652}ûü\u{200e}\u{200f}\u{6d2}"),
    ("cp1257", "€�‚�„…†‡�‰�‹�¨ˇ¸�‘’“”•–—�™�›�¯˛�\u{a0}�¢£¤�¦§Ø©Ŗ«¬\u{ad}®Æ°±²³´µ¶·ø¹ŗ»¼½¾æĄĮĀĆÄÅĘĒČÉŹĖĢĶĪĻŠŃŅÓŌÕÖ×ŲŁŚŪÜŻŽßąįāćäåęēčéźėģķīļšńņóōõö÷ųłśūüżž˙"),
    ("cp1258", "€�‚ƒ„…†‡ˆ‰�‹Œ����‘’“”•–—˜™�›œ��Ÿ\u{a0}¡¢£¤¥¦§¨©ª«¬\u{ad}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂĂÄÅÆÇÈÉÊË\u{300}ÍÎÏĐÑ\u{309}ÓÔƠÖ×ØÙÚÛÜƯ\u{303}ßàáâăäåæçèéêë\u{301}íîïđñ\u{323}óôơö÷øùúûüư₫ÿ"),
    ("cp437", "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}"),
    ("cp850", "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}"),
    ("cp852", "ÇüéâäůćçłëŐőîŹÄĆÉĹĺôöĽľŚśÖÜŤťŁ×čáíóúĄąŽžĘę¬źČş«»░▒▓│┤ÁÂĚŞ╣║╗╝Żż┐└┴┬├─┼Ăă╚╔╩╦╠═╬¤đĐĎËďŇÍÎě┘┌█▄ŢŮ▀ÓßÔŃńňŠšŔÚŕŰýÝţ´\u{ad}˝˛ˇ˘§÷¸°¨˙űŘř■\u{a0}"),
    ("cp866", "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмноп░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀рстуфхцчшщъыьэюяЁёЄєЇїЎў°∙·√№¤■\u{a0}"),
    ("koi8-r", "─│┌┐└┘├┤┬┴┼▀▄█▌▐░▒▓⌠■∙√≈≤≥\u{a0}⌡°²·÷═║╒ё╓╔╕╖╗╘╙╚╛╜╝╞╟╠╡Ё╢╣╤╥╦╧╨╩╪╫╬©юабцдефгхийклмнопярстужвьызшэщчъЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ"),
    ("koi8-u", "─│┌┐└┘├┤┬┴┼▀▄█▌▐░▒▓⌠■∙√≈≤≥\u{a0}⌡°²·÷═║╒ёє╔ії╗╘╙╚╛ґ╝╞╟╠╡ЁЄ╣ІЇ╦╧╨╩╪Ґ╬©юабцдефгхийклмнопярстужвьызшэщчъЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ"),
    ("iso8859-2", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}Ą˘Ł¤ĽŚ§¨ŠŞŤŹ\u{ad}ŽŻ°ą˛ł´ľśˇ¸šşťź˝žżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙"),
    ("iso8859-3", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}Ħ˘£¤�Ĥ§¨İŞĞĴ\u{ad}�Ż°ħ²³´µĥ·¸ışğĵ½�żÀÁÂ�ÄĊĈÇÈÉÊËÌÍÎÏ�ÑÒÓÔĠÖ×ĜÙÚÛÜŬŜßàáâ�äċĉçèéêëìíîï�ñòóôġö÷ĝùúûüŭŝ˙"),
    ("iso8859-4", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}ĄĸŖ¤ĨĻ§¨ŠĒĢŦ\u{ad}Ž¯°ą˛ŗ´ĩļˇ¸šēģŧŊžŋĀÁÂÃÄÅÆĮČÉĘËĖÍÎĪĐŅŌĶÔÕÖ×ØŲÚÛÜŨŪßāáâãäåæįčéęëėíîīđņōķôõö÷øųúûüũū˙"),
    ("iso8859-5", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}ЁЂЃЄЅІЇЈЉЊЋЌ\u{ad}ЎЏАБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмнопрстуфхцчшщъыьэюя№ёђѓєѕіїјљњћќ§ўџ"),
    ("iso8859-6", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}���¤�������\u{60c}\u{ad}�������������\u{61b}���\u{61f}�\u{621}\u{622}\u{623}\u{624}\u{625}\u{626}\u{627}\u{628}\u{629}\u{62a}\u{62b}\u{62c}\u{62d}\u{62e}\u{62f}\u{630}\u{631}\u{632}\u{633}\u{634}\u{635}\u{636}\u{637}\u{638}\u{639}\u{63a}�����\u{640}\u{641}\u{642}\u{643}\u{644}\u{645}\u{646}\u{647}\u{648}\u{649}\u{64a}\u{64b}\u{64c}\u{64d}\u{64e}\u{64f}\u{650}\u{651}\u{652}�������������"),
    ("iso8859-7", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}‘’£€₯¦§¨©ͺ«¬\u{ad}�―°±²³΄΅Ά·ΈΉΊ»Ό½ΎΏΐΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡ�ΣΤΥΦΧΨΩΪΫάέήίΰαβγδεζηθικλμνξοπρςστυφχψωϊϋόύώ�"),
    ("iso8859-8", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}�¢£¤¥¦§¨©×«¬\u{ad}®¯°±²³´µ¶·¸¹÷»¼½¾��������������������������������‗\u{5d0}\u{5d1}\u{5d2}\u{5d3}\u{5d4}\u{5d5}\u{5d6}\u{5d7}\u{5d8}\u{5d9}\u{5da}\u{5db}\u{5dc}\u{5dd}\u{5de}\u{5df}\u{5e0}\u{5e1}\u{5e2}\u{5e3}\u{5e4}\u{5e5}\u{5e6}\u{5e7}\u{5e8}\u{5e9}\u{5ea}��\u{200e}\u{200f}�"),
    ("iso8859-9", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}¡¢£¤¥¦§¨©ª«¬\u{ad}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏĞÑÒÓÔÕÖ×ØÙÚÛÜİŞßàáâãäåæçèéêëìíîïğñòóôõö÷øùúûüışÿ"),
    ("iso8859-10", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}ĄĒĢĪĨĶ§ĻĐŠŦŽ\u{ad}ŪŊ°ąēģīĩķ·ļđšŧž―ūŋĀÁÂÃÄÅÆĮČÉĘËĖÍÎÏÐŅŌÓÔÕÖŨØŲÚÛÜÝÞßāáâãäåæįčéęëėíîïðņōóôõöũøųúûüýþĸ"),
    ("iso8859-13", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}”¢£¤„¦§Ø©Ŗ«¬\u{ad}®Æ°±²³“µ¶·ø¹ŗ»¼½¾æĄĮĀĆÄÅĘĒČÉŹĖĢĶĪĻŠŃŅÓŌÕÖ×ŲŁŚŪÜŻŽßąįāćäåęēčéźėģķīļšńņóōõö÷ųłśūüżž’"),
    ("iso8859-14", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}Ḃḃ£ĊċḊ§Ẁ©ẂḋỲ\u{ad}®ŸḞḟĠġṀṁ¶ṖẁṗẃṠỳẄẅṡÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏŴÑÒÓÔÕÖṪØÙÚÛÜÝŶßàáâãäåæçèéêëìíîïŵñòóôõöṫøùúûüýŷÿ"),
    ("iso8859-15", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}¡¢£€¥Š§š©ª«¬\u{ad}®¯°±²³Žµ¶·ž¹º»ŒœŸ¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ"),
    ("iso8859-16", "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8a}\u{8b}\u{8c}\u{8d}\u{8e}\u{8f}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9a}\u{9b}\u{9c}\u{9d}\u{9e}\u{9f}\u{a0}ĄąŁ€„Š§š©Ș«Ź\u{ad}źŻ°±ČłŽ”¶·žčș»ŒœŸżÀÁÂĂÄĆÆÇÈÉÊËÌÍÎÏĐŃÒÓÔŐÖŚŰÙÚÛÜĘȚßàáâăäćæçèéêëìíîïđńòóôőöśűùúûüęțÿ"),
    ("mac-roman", "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{f8ff}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ"),
];

thread_local! {
    // The error handlers that the program gave to codecs.register_error()
    static HANDLERS: Cell<Option<&'static RefCell<Vec<(Str, V)>>>> = const { Cell::new(None) };
    // What finds the codecs that the program gave to codecs.register()
    static OTHERS: Cell<Option<&'static V>> = const { Cell::new(None) };
}

fn handlers() -> &'static RefCell<Vec<(Str, V)>> {
    HANDLERS.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static RefCell<Vec<(Str, V)>> = Box::leak(Box::new(RefCell::new(Vec::new())));
            slot.set(Some(all));
            all
        }
    })
}

pub fn codec_handler(name: &Str, f: &V) {
    handlers().borrow_mut().insert(0, (name.clone(), f.clone()));
}

pub fn codec_others(f: &V) {
    let kept: &'static V = Box::leak(Box::new(f.clone()));
    OTHERS.with(|slot| slot.set(Some(kept)));
}

fn handler(name: &str) -> Option<V> {
    handlers().borrow().iter().find(|(own, _)| own.as_str() == name).map(|(_, f)| f.clone())
}

// What a handler gives in the place of what it was told of, and where to go on
fn given_instead(f: &V, given: Exc, size: usize, usage: &str) -> R<(V, usize)> {
    new_text(call(f, &[given.value()], &[])?, size, usage)
}

fn new_text(given: V, size: usize, usage: &str) -> R<(V, usize)> {
    match given {
        V::Tuple(parts) if parts.len() == 2 && (matches!(parts[0], V::Str(_)) || usage.starts_with("encoding") && matches!(parts[0], V::Bytes(_))) => {
            let mut at = to_index(&parts[1])?;
            if at < 0 {
                at += size as i64;
            }
            if at < 0 || at > size as i64 {
                return Err(raise(k::INDEX_ERROR, &format!("position {} from error handler out of bounds", at)));
            }
            Ok((parts[0].clone(), at as usize))
        }
        _ => Err(type_error(usage)),
    }
}

// Encodes or decodes with a codec that this module doesn't know.
fn other_codec(way: &str, object: V, encoding: &str, errors: &str, unknown: Exc) -> R<V> {
    match OTHERS.with(|slot| slot.get()).cloned() {
        Some(f) => call(&f, &[V::Str(Str::new(way)), object, V::Str(Str::new(encoding)), V::Str(Str::new(errors))], &[]),
        None => Err(unknown),
    }
}

// The name of an encoding as this module knows it
fn known(encoding: &str) -> R<&'static str> {
    let mut key = String::new();
    for c in encoding.chars() {
        match c {
            '_' | ' ' => key.push('-'),
            _ => for c in c.to_lowercase() {
                key.push(c);
            },
        }
    }
    Ok(match key.as_str() {
        "utf-8" | "utf8" | "u8" | "utf" | "cp65001" => "utf-8",
        "utf-8-sig" | "utf8-sig" => "utf-8-sig",
        "ascii" | "us-ascii" | "646" | "ansi-x3.4-1968" => "ascii",
        "latin-1" | "latin1" | "latin" | "iso-8859-1" | "iso8859-1" | "8859" | "cp819" | "l1" => "latin-1",
        "utf-7" | "utf7" | "u7" | "unicode-1-1-utf-7" => "utf-7",
        "utf-16" | "utf16" | "u16" => "utf-16",
        "utf-16-le" | "utf-16le" | "utf16-le" => "utf-16-le",
        "utf-16-be" | "utf-16be" | "utf16-be" => "utf-16-be",
        "utf-32" | "utf32" | "u32" => "utf-32",
        "utf-32-le" | "utf-32le" | "utf32-le" => "utf-32-le",
        "utf-32-be" | "utf-32be" | "utf32-be" => "utf-32-be",
        "unicode-escape" | "unicodeescape" => "unicodeescape",
        "raw-unicode-escape" | "rawunicodeescape" => "rawunicodeescape",
        "idna" => "idna",
        "punycode" => "punycode",
        other => {
            let short = other.replace("windows-", "cp").replace("iso-8859-", "iso8859-").replace("ibm", "cp").replace("macroman", "mac-roman")
                .replace("latin-2", "iso8859-2").replace("latin2", "iso8859-2").replace("latin9", "iso8859-15").replace("latin-9", "iso8859-15");
            for (name, _) in TABLES.iter() {
                if *name == short.as_str() || name.replace('-', "") == short {
                    return Ok(name);
                }
            }
            match wide_name(short.as_str()) {
                Some(name) => name,
                None => return Err(raise(k::LOOKUP_ERROR, &format!("unknown encoding: {}", encoding))),
            }
        }
    })
}

fn table(name: &str) -> Vec<char> {
    for (own, chars) in TABLES.iter() {
        if *own == name {
            return chars.chars().collect();
        }
    }
    Vec::new()
}

fn failure(class: u32, name: &str, object: V, start: usize, end: usize, why: &str) -> Exc {
    raise_value(&new_exception(&builtin_class(class), &[
        V::Str(Str::new(name)), object, V::Int(start as i64), V::Int(end as i64), V::Str(Str::new(why)),
    ]))
}

// What str() shows of such an error, or None when its parts are missing
pub fn unicode_error_text(i: &Rc<Instance>, decoding: bool) -> R<Option<String>> {
    let translating = i.class().is_builtin(k::UNICODE_TRANSLATE_ERROR);
    let named = if translating { Some(V::Str(Str::new(""))) } else { i.get(n::encoding) };
    let (name, object, start, end, why) = match (named, i.get(n::object), i.get(n::start), i.get(n::end), i.get(n::reason)) {
        (Some(a), Some(b), Some(c), Some(d), Some(e)) => (text(&a)?, b, to_index(&c)?, to_index(&d)?, text(&e)?),
        _ => return Ok(None),
    };
    let shown = if end == start + 1 {
        match &object {
            V::Str(s) if !decoding => match s.as_str().chars().nth(start as usize) {
                Some(c) => format!("character '{}'", escaped(c)),
                None => "character".to_string(),
            },
            object => {
                let bytes = bytes_of(object)?;
                format!("byte 0x{:02x}", if (start as usize) < bytes.len() { bytes[start as usize] } else { 0 })
            }
        }
    } else {
        (if decoding { "bytes" } else { "characters" }).to_string()
    };
    let place = if end == start + 1 { format!("position {}", start) } else { format!("position {}-{}", start, end - 1) };
    if translating {
        return Ok(Some(format!("can't translate {} in {}: {}", shown, place, why.as_str())));
    }
    Ok(Some(format!(
        "'{}' codec can't {} {} in {}: {}", name.as_str(), if decoding { "decode" } else { "encode" }, shown, place, why.as_str())))
}

// Decoding

// Deals with bytes that mean nothing, and says where to go on.
pub fn bad(out: &mut String, name: &str, bytes: &[u8], start: usize, end: usize, why: &str, errors: &str) -> R<usize> {
    let wrong = || failure(k::UNICODE_DECODE_ERROR, name, V::Bytes(Rc::new(bytes.to_vec())), start, end, why);
    match errors {
        "ignore" => {}
        "replace" => out.push('\u{fffd}'),
        "backslashreplace" => {
            let mut i = start;
            while i < end && i < bytes.len() {
                out.push_str(&format!("\\x{:02x}", bytes[i]));
                i += 1;
            }
        }
        "surrogateescape" => {
            let mut i = start;
            while i < end && i < start + 4 && i < bytes.len() && bytes[i] >= 128 {
                out.push(char_of(0xdc00 + bytes[i] as u32));
                i += 1;
            }
            return if i == start { Err(wrong()) } else { Ok(i) };
        }
        "surrogatepass" => {
            let size = if name.starts_with("utf-16") { 2 } else if name.starts_with("utf-32") { 4 } else { 0 };
            if size > 0 && start + size <= bytes.len() {
                let mut code: u32 = 0;
                for i in 0..size {
                    code = code << 8 | bytes[start + if name.ends_with("be") { i } else { size - 1 - i }] as u32;
                }
                if code >= 0xd800 && code < 0xe000 {
                    out.push(char_of(code));
                    return Ok(start + size);
                }
            }
            return Err(wrong());
        }
        "strict" => return Err(wrong()),
        _ => match handler(errors) {
            Some(f) => {
                let given = wrong();
                let shown = given.value();
                let usage = "decoding error handler must return (str, int) tuple";
                // It may put other bytes in the place of these. The rest then comes from those.
                let new = call(&f, &[shown.clone()], &[])?;
                let other = match &getattr(&shown, n::object)? {
                    V::Bytes(b) if b.len() == bytes.len() && b[..] == *bytes => None,
                    V::Bytes(b) => Some(b.clone()),
                    _ => return Err(type_error("UnicodeError 'object' attribute must be a bytes")),
                };
                let (new, at) = new_text(new, match &other {
                    Some(b) => b.len(),
                    None => bytes.len(),
                }, usage)?;
                if let V::Str(s) = new {
                    out.push_str(s.as_str());
                }
                if let Some(b) = other {
                    out.push_str(decode(&b[at..], name, errors)?.as_str());
                    return Ok(bytes.len());
                }
                return Ok(at);
            }
            None => return Err(raise(k::LOOKUP_ERROR, &format!("unknown error handler name '{}'", errors))),
        },
    }
    Ok(end)
}

pub fn decode(bytes: &[u8], encoding: &str, errors: &str) -> R<Str> {
    if encoding == "utf-8" {
        return decode_utf8(bytes, errors);
    }
    let name = match known(encoding) {
        Ok(name) => name,
        Err(e) => return match other_codec("decode", V::Bytes(Rc::new(bytes.to_vec())), encoding, errors, e)? {
            V::Str(s) => Ok(s),
            other => Err(type_error(&format!("'{}' decoder returned '{}' instead of 'str'; use codecs.decode() to decode to \
arbitrary types", encoding, type_name(&other)))),
        },
    };
    let mut out = String::new();
    match name {
        "utf-8" => return decode_utf8(bytes, errors),
        "utf-8-sig" => return decode_utf8(if bytes.starts_with(&[0xef, 0xbb, 0xbf]) { &bytes[3..] } else { bytes }, errors),
        "punycode" => match decode_punycode(bytes) {
            Ok(text) => out = text,
            Err((at, why)) => {
                bad(&mut out, "punycode", bytes, at, at + 1, why, errors)?;
            }
        },
        "idna" if bytes.is_ascii() && bytes.windows(4).any(|w| w.eq_ignore_ascii_case(b"xn--")) => {
            let mut first = true;
            for label in bytes.split(|b| *b == b'.') {
                if !first {
                    out.push('.');
                }
                first = false;
                if label.len() > 4 && label[..4].eq_ignore_ascii_case(b"xn--") {
                    match decode_punycode(&label[4..]) {
                        Ok(text) => out.push_str(&text),
                        Err((at, why)) => {
                            bad(&mut out, "idna", bytes, at, at + 1, why, errors)?;
                        }
                    }
                } else {
                    out.extend(label.iter().map(|b| (*b as char).to_ascii_lowercase()));
                }
            }
        }
        "ascii" | "idna" => {
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] < 128 {
                    out.push(bytes[i] as char);
                    i += 1;
                } else {
                    i = bad(&mut out, "ascii", bytes, i, i + 1, "ordinal not in range(128)", errors)?;
                }
            }
        }
        "latin-1" => out = bytes.iter().map(|b| *b as char).collect(),
        "utf-7" => decode_utf7(bytes, errors, &mut out)?,
        "utf-16" | "utf-16-le" | "utf-16-be" => decode_utf16(bytes, name, errors, &mut out)?,
        "utf-32" | "utf-32-le" | "utf-32-be" => decode_utf32(bytes, name, errors, &mut out)?,
        "unicodeescape" => decode_escapes(bytes, false, errors, &mut out)?,
        "rawunicodeescape" => decode_escapes(bytes, true, errors, &mut out)?,
        _ => {
            if let Some(name) = wide_name(&name.replace('_', "-")) {
                decode_wide(bytes, name, errors, &mut out)?;
                return Ok(Str::from(out));
            }
            let table = table(name);
            let mut i = 0;
            while i < bytes.len() {
                let b = bytes[i];
                if b < 128 {
                    out.push(b as char);
                } else {
                    let c = table[b as usize - 128];
                    if c == '\u{fffd}' {
                        i = bad(&mut out, "charmap", bytes, i, i + 1, "character maps to <undefined>", errors)?;
                        continue;
                    }
                    out.push(c);
                }
                i += 1;
            }
        }
    }
    Ok(Str::from(out))
}

fn decode_utf8(bytes: &[u8], errors: &str) -> R<Str> {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(Str::new(s));
    }
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        // How many bytes follow, and between which the first of them must be
        let (more, low, high) = match b {
            0..=0x7f => {
                out.push(b as char);
                i += 1;
                continue;
            }
            0xc2..=0xdf => (1, 0x80, 0xbf),
            0xe0 => (2, 0xa0, 0xbf),
            0xed => (2, 0x80, 0x9f),
            0xe1..=0xef => (2, 0x80, 0xbf),
            0xf0 => (3, 0x90, 0xbf),
            0xf1..=0xf3 => (3, 0x80, 0xbf),
            0xf4 => (3, 0x80, 0x8f),
            _ => {
                i = bad(&mut out, "utf-8", bytes, i, i + 1, "invalid start byte", errors)?;
                continue;
            }
        };
        let mut good = 0;
        while good < more && i + 1 + good < bytes.len() {
            let c = bytes[i + 1 + good];
            let fits = if good == 0 { c >= low && c <= high } else { c >= 0x80 && c <= 0xbf };
            if !fits {
                break;
            }
            good += 1;
        }
        let end = i + 1 + good;
        if b == 0xed && good == 0 && errors == "surrogatepass" && i + 2 < bytes.len() && bytes[i + 1] >= 0xa0 && bytes[i + 1] < 0xc0
            && bytes[i + 2] & 0xc0 == 0x80 {
            out.push(char_of(0xd000 + (((bytes[i + 1] & 0x3f) as u32) << 6) + (bytes[i + 2] & 0x3f) as u32));
            i += 3;
            continue;
        }
        if good == more {
            if let Ok(s) = std::str::from_utf8(&bytes[i..end]) {
                out.push_str(s);
            }
            i = end;
        } else {
            let why = if end >= bytes.len() { "unexpected end of data" } else { "invalid continuation byte" };
            i = bad(&mut out, "utf-8", bytes, i, end, why, errors)?;
        }
    }
    Ok(Str::from(out))
}

const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn decode_utf7(bytes: &[u8], errors: &str, out: &mut String) -> R<()> {
    let mut i = 0;
    // Where the "+" of the characters in base64 is, while these last
    let mut shift: Option<usize> = None;
    let (mut bits, mut buffer, mut half) = (0u32, 0u32, 0u32);
    loop {
        if i >= bytes.len() {
            let start = match shift.take() {
                Some(start) if half != 0 || bits >= 6 || bits > 0 && buffer != 0 => start,
                _ => return Ok(()),
            };
            i = bad(out, "utf7", bytes, start, bytes.len(), "unterminated shift sequence", errors)?;
            continue;
        }
        let b = bytes[i];
        if let Some(start) = shift {
            if let Some(digit) = BASE64.iter().position(|x| *x == b) {
                buffer = buffer << 6 | digit as u32;
                bits += 6;
                i += 1;
                if bits >= 16 {
                    bits -= 16;
                    let unit = (buffer >> bits) & 0xffff;
                    buffer &= (1 << bits) - 1;
                    if half != 0 {
                        if unit >= 0xdc00 && unit < 0xe000 {
                            out.push(char_of(0x10000 + ((half - 0xd800) << 10) + (unit - 0xdc00)));
                            half = 0;
                            continue;
                        }
                        out.push(char_of(half));
                        half = 0;
                    }
                    if unit >= 0xd800 && unit < 0xdc00 {
                        half = unit;
                    } else {
                        out.push(char_of(unit));
                    }
                }
                continue;
            }
            shift = None;
            if bits >= 6 || bits > 0 && buffer != 0 {
                let why = if bits >= 6 { "partial character in base-64 sequence" } else { "non-zero padding bits in base-64 sequence" };
                i = bad(out, "utf7", bytes, start, i + 1, why, errors)?;
                continue;
            }
            if half != 0 && b < 128 && b != b'+' {
                out.push(char_of(half));
            }
            half = 0;
            if b == b'-' {
                i += 1;
            }
        } else if b == b'+' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'-' {
                out.push('+');
                i += 2;
            } else if i + 1 < bytes.len() && !BASE64.contains(&bytes[i + 1]) {
                i = bad(out, "utf7", bytes, i, i + 2, "ill-formed sequence", errors)?;
            } else {
                shift = Some(i);
                bits = 0;
                buffer = 0;
                half = 0;
                i += 1;
            }
        } else if b < 128 {
            out.push(b as char);
            i += 1;
        } else {
            i = bad(out, "utf7", bytes, i, i + 1, "unexpected special character", errors)?;
        }
    }
}

fn encode_utf7(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut shifted = false;
    let (mut bits, mut buffer) = (0u32, 0u32);
    for c in text.chars() {
        let code = code_of(c);
        let direct = matches!(c, '\t' | '\n' | '\r' | ' '..='}') && c != '+' && c != '\\';
        if direct || c == '+' && !shifted {
            if shifted {
                if bits > 0 {
                    out.push(BASE64[(buffer << (6 - bits)) as usize & 63]);
                    bits = 0;
                    buffer = 0;
                }
                shifted = false;
                if c == '-' || BASE64.contains(&(code as u8)) {
                    out.push(b'-');
                }
            }
            out.push(code as u8);
            if c == '+' {
                out.push(b'-');
            }
            continue;
        }
        if !shifted {
            out.push(b'+');
            shifted = true;
        }
        let units = if code >= 0x10000 { [0xd800 + ((code - 0x10000) >> 10), 0xdc00 + ((code - 0x10000) & 0x3ff)] } else { [code, 0x10000] };
        for unit in units {
            if unit < 0x10000 {
                buffer = buffer << 16 | unit;
                bits += 16;
                while bits >= 6 {
                    bits -= 6;
                    out.push(BASE64[(buffer >> bits) as usize & 63]);
                }
                buffer &= (1 << bits) - 1;
            }
        }
    }
    if bits > 0 {
        out.push(BASE64[(buffer << (6 - bits)) as usize & 63]);
    }
    if shifted {
        out.push(b'-');
    }
    out
}

fn decode_utf16(bytes: &[u8], name: &str, errors: &str, out: &mut String) -> R<()> {
    let mut i = 0;
    let mut big = name == "utf-16-be";
    if name == "utf-16" && bytes.len() >= 2 {
        if bytes[0] == 0xfe && bytes[1] == 0xff {
            big = true;
            i = 2;
        } else if bytes[0] == 0xff && bytes[1] == 0xfe {
            i = 2;
        }
    }
    let shown = if big { "utf-16-be" } else { "utf-16-le" };
    let unit = |at: usize| if big { (bytes[at] as u32) << 8 | bytes[at + 1] as u32 } else { (bytes[at + 1] as u32) << 8 | bytes[at] as u32 };
    while i < bytes.len() {
        if i + 1 >= bytes.len() {
            i = bad(out, shown, bytes, i, i + 1, "truncated data", errors)?;
            continue;
        }
        let mut code = unit(i);
        let mut len = 2;
        if code >= 0xd800 && code < 0xdc00 {
            if i + 3 >= bytes.len() {
                i = bad(out, shown, bytes, i, bytes.len(), "unexpected end of data", errors)?;
                continue;
            }
            let low = unit(i + 2);
            if low >= 0xdc00 && low < 0xe000 {
                code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                len = 4;
            }
        }
        match char::from_u32(code) {
            Some(c) => out.push(c),
            None => {
                i = bad(out, shown, bytes, i, i + 2, if code < 0xdc00 { "illegal UTF-16 surrogate" } else { "illegal encoding" }, errors)?;
                continue;
            }
        }
        i += len;
    }
    Ok(())
}

fn decode_utf32(bytes: &[u8], name: &str, errors: &str, out: &mut String) -> R<()> {
    let mut i = 0;
    let mut big = name == "utf-32-be";
    if name == "utf-32" && bytes.len() >= 4 {
        if bytes[..4] == [0, 0, 0xfe, 0xff] {
            big = true;
            i = 4;
        } else if bytes[..4] == [0xff, 0xfe, 0, 0] {
            i = 4;
        }
    }
    let shown = if big { "utf-32-be" } else { "utf-32-le" };
    while i < bytes.len() {
        if i + 3 >= bytes.len() {
            i = bad(out, shown, bytes, i, bytes.len(), "truncated data", errors)?;
            continue;
        }
        let mut code: u32 = 0;
        for j in 0..4 {
            code = code << 8 | bytes[i + if big { j } else { 3 - j }] as u32;
        }
        match char::from_u32(code) {
            Some(c) => out.push(c),
            None => {
                i = bad(out, shown, bytes, i, i + 4, if code < 0x110000 {
                    "code point in surrogate code point range(0xd800, 0xe000)"
                } else {
                    "code point not in range(0x110000)"
                }, errors)?;
                continue;
            }
        }
        i += 4;
    }
    Ok(())
}

fn decode_escapes(bytes: &[u8], raw: bool, errors: &str, out: &mut String) -> R<()> {
    let shown = if raw { "rawunicodeescape" } else { "unicodeescape" };
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i] as char);
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        if i >= bytes.len() {
            if raw {
                out.push('\\');
                return Ok(());
            }
            i = bad(out, shown, bytes, start, i, "\\ at end of string", errors)?;
            continue;
        }
        let c = bytes[i];
        i += 1;
        if raw && c != b'u' && c != b'U' {
            out.push('\\');
            out.push(c as char);
            continue;
        }
        let digits = match c {
            b'x' => 2,
            b'u' => 4,
            b'U' => 8,
            _ => 0,
        };
        if digits > 0 {
            let mut code: u32 = 0;
            let mut seen = 0;
            while seen < digits && i < bytes.len() {
                match (bytes[i] as char).to_digit(16) {
                    Some(d) => code = code.wrapping_mul(16) + d,
                    None => break,
                }
                seen += 1;
                i += 1;
            }
            if seen < digits {
                let why = match c {
                    b'x' => "truncated \\xXX escape",
                    b'u' => "truncated \\uXXXX escape",
                    _ => "truncated \\UXXXXXXXX escape",
                };
                i = bad(out, shown, bytes, start, i, why, errors)?;
                continue;
            }
            if code < 0x110000 {
                out.push(char_of(code));
            } else {
                i = bad(out, shown, bytes, start, i, if raw { "\\Uxxxxxxxx out of range" } else { "illegal Unicode character" }, errors)?;
            }
            continue;
        }
        match c {
            b'\n' => {}
            b'\\' | b'\'' | b'"' => out.push(c as char),
            b'a' => out.push('\u{7}'),
            b'b' => out.push('\u{8}'),
            b'f' => out.push('\u{c}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'v' => out.push('\u{b}'),
            b'0'..=b'7' => {
                let mut code = (c - b'0') as u32;
                let mut seen = 1;
                while seen < 3 && i < bytes.len() && bytes[i] >= b'0' && bytes[i] <= b'7' {
                    code = code * 8 + (bytes[i] - b'0') as u32;
                    seen += 1;
                    i += 1;
                }
                if let Some(c) = char::from_u32(code) {
                    out.push(c);
                }
            }
            b'N' => {
                let mut end = i;
                while end < bytes.len() && bytes[end] != b'}' {
                    end += 1;
                }
                i = bad(out, shown, bytes, start, if end < bytes.len() { end + 1 } else { end }, "unknown Unicode character name", errors)?;
            }
            _ => {
                out.push('\\');
                out.push(c as char);
            }
        }
    }
    Ok(())
}

// Encoding

fn encode_utf8(text: &Str, errors: &str) -> R<Vec<u8>> {
    if !has_halves(text.as_str()) {
        return Ok(text.as_bytes().to_vec());
    }
    let mut out = Vec::new();
    let chars: Vec<char> = text.as_str().chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let mut end = i;
        while end < chars.len() && is_half(chars[end]) {
            end += 1;
        }
        if end == i {
            out.extend_from_slice(chars[i].to_string().as_bytes());
            i += 1;
        } else {
            i = replaced(&mut out, text, &chars, i, end, ("utf-8", "surrogates not allowed"), errors)?;
        }
    }
    Ok(out)
}

// Text that a handler gives, in the encoding `name`; whether it has the characters
fn put_text(out: &mut Vec<u8>, text: &str, name: &str) -> bool {
    match name {
        "ascii" | "latin-1" | "idna" | "utf-8" => {
            if name == "utf-8" && !has_halves(text) || text.is_ascii() {
                out.extend_from_slice(text.as_bytes());
                return true;
            }
            if name != "latin-1" || !text.chars().all(|c| (c as u32) < 256) {
                return false;
            }
            out.extend(text.chars().map(|c| c as u8));
            true
        }
        // A replacement has no mark of the order of its bytes.
        _ => match encode(&Str::new(text), match name {
            "utf-16" => "utf-16-le",
            "utf-32" => "utf-32-le",
            _ => name,
        }, "strict") {
            Ok(bytes) => {
                out.extend_from_slice(&bytes);
                true
            }
            Err(_) => false,
        },
    }
}

// Deals with characters that have no bytes, given with the codec and the reason, and says where to go on.
pub fn replaced(out: &mut Vec<u8>, text: &Str, chars: &[char], start: usize, end: usize, about: (&str, &str), errors: &str) -> R<usize> {
    replaced_as(out, text, chars, (start, end), about, about.0, errors)
}

// `name` is that of the codec, where the error tells another one.
fn replaced_as(out: &mut Vec<u8>, text: &Str, chars: &[char], span: (usize, usize), about: (&str, &str), name: &str, errors: &str) -> R<usize> {
    let (start, end) = span;
    let wrong = |start: usize| failure(k::UNICODE_ENCODE_ERROR, about.0, V::Str(text.clone()), start, end, about.1);
    let run = &chars[start..end];
    let new = match errors {
        "ignore" => String::new(),
        "replace" => "?".repeat(end - start),
        "xmlcharrefreplace" => run.iter().map(|c| format!("&#{};", code_of(*c))).collect(),
        "backslashreplace" | "namereplace" => run.iter().map(|c| escaped(*c)).collect(),
        "surrogateescape" => {
            let fits = run.iter().take_while(|c| matches!(code_of(**c), 0xdc80..=0xdcff)).count();
            if fits < run.len() {
                // These codecs go over the ones that fit first.
                return Err(wrong(if matches!(about.0, "ascii" | "latin-1" | "utf-8") { start + fits } else { start }));
            }
            if name.starts_with("utf-16") && fits % 2 != 0 || name.starts_with("utf-32") && fits % 4 != 0 {
                return Err(wrong(start));
            }
            out.extend(run.iter().map(|c| (code_of(*c) - 0xdc00) as u8));
            return Ok(end);
        }
        "surrogatepass" if name.starts_with("utf-") && run.iter().all(|c| is_half(*c)) => {
            for c in run.iter() {
                let code = code_of(*c);
                let (high, low) = ((code >> 8) as u8, code as u8);
                match name {
                    "utf-8" => out.extend_from_slice(&[0xed, 0x80 | ((code >> 6) & 0x3f) as u8, 0x80 | (code & 0x3f) as u8]),
                    "utf-16-be" => out.extend_from_slice(&[high, low]),
                    "utf-32-be" => out.extend_from_slice(&[0, 0, high, low]),
                    "utf-16" | "utf-16-le" => out.extend_from_slice(&[low, high]),
                    _ => out.extend_from_slice(&[low, high, 0, 0]),
                }
            }
            return Ok(end);
        }
        "strict" | "surrogatepass" => return Err(wrong(start)),
        _ => match handler(errors) {
            Some(f) => {
                return match given_instead(&f, wrong(start), chars.len(), "encoding error handler must return (str/bytes, int) tuple")? {
                    (V::Bytes(b), _) if name.starts_with("utf-16") && b.len() % 2 != 0 || name.starts_with("utf-32") && b.len() % 4 != 0 => {
                        Err(wrong(start))
                    }
                    (V::Bytes(b), at) => {
                        out.extend_from_slice(&b);
                        Ok(at)
                    }
                    (V::Str(s), at) if put_text(out, s.as_str(), name) => Ok(at),
                    _ => Err(wrong(start)),
                };
            }
            None => return Err(raise(k::LOOKUP_ERROR, &format!("unknown error handler name '{}'", errors))),
        },
    };
    if put_text(out, &new, name) { Ok(end) } else { Err(wrong(start)) }
}

pub fn encode(text: &Str, encoding: &str, errors: &str) -> R<Vec<u8>> {
    if encoding == "utf-8" {
        return encode_utf8(text, errors);
    }
    let name = match known(encoding) {
        Ok(name) => name,
        Err(e) => return match other_codec("encode", V::Str(text.clone()), encoding, errors, e)? {
            V::Bytes(b) => Ok(b.to_vec()),
            other => Err(type_error(&format!("'{}' encoder returned '{}' instead of 'bytes'; use codecs.encode() to encode to \
arbitrary types", encoding, type_name(&other)))),
        },
    };
    let mut out: Vec<u8> = Vec::new();
    let most = match name {
        "utf-8" => return encode_utf8(text, errors),
        "utf-8-sig" => {
            out.extend_from_slice(&[0xef, 0xbb, 0xbf]);
            out.extend_from_slice(&encode_utf8(text, errors)?);
            return Ok(out);
        }
        "utf-16" | "utf-16-le" | "utf-16-be" => {
            let big = name == "utf-16-be";
            let push = |out: &mut Vec<u8>, u: u32| if big {
                out.extend_from_slice(&[(u >> 8) as u8, u as u8]);
            } else {
                out.extend_from_slice(&[u as u8, (u >> 8) as u8]);
            };
            if name == "utf-16" {
                push(&mut out, 0xfeff);
            }
            let chars: Vec<char> = text.as_str().chars().collect();
            let mut i = 0;
            while i < chars.len() {
                let code = chars[i] as u32;
                if is_half(chars[i]) {
                    i = replaced(&mut out, text, &chars, i, i + 1, (name, "surrogates not allowed"), errors)?;
                    continue;
                }
                if code >= 0x10000 {
                    push(&mut out, 0xd800 + ((code - 0x10000) >> 10));
                    push(&mut out, 0xdc00 + ((code - 0x10000) & 0x3ff));
                } else {
                    push(&mut out, code);
                }
                i += 1;
            }
            return Ok(out);
        }
        "utf-32" | "utf-32-le" | "utf-32-be" => {
            if name == "utf-32" {
                out.extend_from_slice(&[0xff, 0xfe, 0, 0]);
            }
            let chars: Vec<char> = text.as_str().chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if is_half(chars[i]) {
                    i = replaced(&mut out, text, &chars, i, i + 1, (name, "surrogates not allowed"), errors)?;
                    continue;
                }
                let code = chars[i] as u32;
                let parts = [code as u8, (code >> 8) as u8, (code >> 16) as u8, (code >> 24) as u8];
                for j in 0..4 {
                    out.push(parts[if name == "utf-32-be" { 3 - j } else { j }]);
                }
                i += 1;
            }
            return Ok(out);
        }
        "utf-7" => return Ok(encode_utf7(text.as_str())),
        "punycode" => return Ok(encode_punycode(text.as_str())),
        // A label that isn't ASCII becomes punycode after "xn--", in lower case as nameprep would mostly have it.
        "idna" if !text.as_str().is_ascii() => {
            let mut first = true;
            for label in text.as_str().split(['.', '\u{3002}', '\u{ff0e}', '\u{ff61}']) {
                if !first {
                    out.push(b'.');
                }
                first = false;
                if label.is_ascii() {
                    out.extend_from_slice(label.as_bytes());
                } else {
                    out.extend_from_slice(b"xn--");
                    out.extend_from_slice(&encode_punycode(&label.to_lowercase()));
                }
            }
            return Ok(out);
        }
        "unicodeescape" | "rawunicodeescape" => {
            for c in text.as_str().chars() {
                let code = c as u32;
                if name == "rawunicodeescape" {
                    if code < 0x100 {
                        out.push(code as u8);
                    } else {
                        out.extend_from_slice(escaped(c).as_bytes());
                    }
                    continue;
                }
                match c {
                    '\\' => out.extend_from_slice(b"\\\\"),
                    '\n' => out.extend_from_slice(b"\\n"),
                    '\r' => out.extend_from_slice(b"\\r"),
                    '\t' => out.extend_from_slice(b"\\t"),
                    _ if code >= 32 && code < 127 => out.push(code as u8),
                    _ => out.extend_from_slice(escaped(c).as_bytes()),
                }
            }
            return Ok(out);
        }
        "ascii" | "idna" => 128,
        "latin-1" => 256,
        _ => 128,
    };
    if let Some(name) = wide_name(&name.replace('_', "-")) {
        return encode_wide(text, name, errors);
    }
    let shown = if matches!(name, "ascii" | "latin-1") { name } else if name == "idna" { "idna" } else { "charmap" };
    let table = if shown == "charmap" { table(name) } else { Vec::new() };
    let find = |c: char| -> Option<u8> {
        if (c as u32) < most {
            return Some(c as u8);
        }
        match table.iter().position(|x| *x == c) {
            Some(i) if c != '\u{fffd}' => Some((i + 128) as u8),
            _ => None,
        }
    };
    let chars: Vec<char> = text.as_str().chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if let Some(b) = find(chars[i]) {
            out.push(b);
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < chars.len() && find(chars[end]).is_none() {
            end += 1;
        }
        let why = if shown == "charmap" { "character maps to <undefined>".to_string() } else { format!("ordinal not in range({})", most) };
        i = replaced_as(&mut out, text, &chars, (i, end), (shown, &why), name, errors)?;
    }
    Ok(out)
}
