// How scripts/generate_sprite.py optimises each icon before it assembles the sprite.
// preset-default shortens path data and drops defaults, comments and editor markup. Ids
// are minified per icon here; the script then prefixes them with the icon's name.
export default {
  multipass: true,
  plugins: ['preset-default'],
};
