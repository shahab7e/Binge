/** For searching: accents, case, the two forms of Persian ی and ک, and the script
    of the digits make no difference. */
export const folded = (text) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").replace(/ي/g, "ی").replace(/ك/g, "ک")
    .replace(/[۰-۹]/g, (d) => d.charCodeAt(0) - 0x6f0).replace(/[٠-٩]/g, (d) => d.charCodeAt(0) - 0x660).toLowerCase();
