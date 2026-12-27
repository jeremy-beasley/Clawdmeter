#include "swipe.h"
#include <stdlib.h>

void swipe_begin(Swipe* s, int x, int y, int panel_width) {
    s->tracking = true;
    s->moved = false;
    s->x0 = (int16_t)x;
    s->y0 = (int16_t)y;
    s->min_dx = (int16_t)(panel_width / SWIPE_WIDTH_DIV);
}

SwipeEvent swipe_move(Swipe* s, int x, int y) {
    if (!s->tracking) return SWIPE_NONE;
    const int dx = x - s->x0, dy = y - s->y0;
    const int slop = s->min_dx / SWIPE_SLOP_DIV;
    if (abs(dx) > slop || abs(dy) > slop) s->moved = true;
    // Mostly sideways: a diagonal drag is not a swipe.
    if (abs(dx) < s->min_dx || abs(dx) < 2 * abs(dy)) return SWIPE_NONE;
    s->tracking = false;
    return dx < 0 ? SWIPE_LEFT : SWIPE_RIGHT;
}

SwipeEvent swipe_end(Swipe* s) {
    const bool tap = s->tracking && !s->moved;
    s->tracking = false;
    return tap ? SWIPE_TAP : SWIPE_NONE;
}

void swipe_cancel(Swipe* s) { s->tracking = false; }
