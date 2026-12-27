#pragma once
// Tells a sideways swipe from a tap. One finger, one answer per touch: a
// swipe fires as soon as the finger has gone far enough sideways, a tap when
// it lifts without having gone anywhere.
//
// Pure (no Arduino / LVGL) so the native tests cover it:
//   pio test -d firmware -e native -f test_swipe
#include <stdint.h>

// How far a swipe travels: this share of the panel's width.
#define SWIPE_WIDTH_DIV 6
// A finger that moved more than this share of the swipe distance and never
// made a swipe is a smudge or a vertical drag, not a tap.
#define SWIPE_SLOP_DIV  2

enum SwipeEvent {
    SWIPE_NONE,
    SWIPE_LEFT,    // the finger went left: next
    SWIPE_RIGHT,   // the finger went right: previous
    SWIPE_TAP,     // lifted where it landed
};

struct Swipe {
    bool    tracking;   // a finger is down and hasn't been answered yet
    bool    moved;      // went past the slop: no longer a tap
    int16_t x0, y0;     // where it landed
    int16_t min_dx;     // how far sideways a swipe is
};

void       swipe_begin(Swipe* s, int x, int y, int panel_width);
SwipeEvent swipe_move(Swipe* s, int x, int y);
SwipeEvent swipe_end(Swipe* s);
void       swipe_cancel(Swipe* s);   // this touch means something else
