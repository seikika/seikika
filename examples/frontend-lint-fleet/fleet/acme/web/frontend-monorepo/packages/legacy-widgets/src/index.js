import $ from 'jquery';

export function carousel(el) {
  $(el).find('.slide').hide().first().show();
}
