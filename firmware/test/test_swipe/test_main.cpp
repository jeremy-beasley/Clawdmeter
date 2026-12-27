#include <unity.h>
#include "swipe.h"

void setUp(void) {}
void tearDown(void) {}

static void test_swipe_fires_once_each_way(void) {
    Swipe s = {};
    swipe_begin(&s, 300, 200, 480);
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_move(&s, 260, 202));
    TEST_ASSERT_EQUAL_INT(SWIPE_LEFT, swipe_move(&s, 215, 210));   // before the lift
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_move(&s, 60, 210));    // one per touch
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_end(&s));              // and no tap after it
    swipe_begin(&s, 100, 200, 480);
    TEST_ASSERT_EQUAL_INT(SWIPE_RIGHT, swipe_move(&s, 200, 190));
}

static void test_still_finger_is_a_tap_on_release(void) {
    Swipe s = {};
    swipe_begin(&s, 240, 240, 480);
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_move(&s, 247, 236));   // a finger never sits still
    TEST_ASSERT_EQUAL_INT(SWIPE_TAP, swipe_end(&s));
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_end(&s));
}

static void test_vertical_and_diagonal_drags_are_nothing(void) {
    Swipe s = {};
    swipe_begin(&s, 240, 100, 480);
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_move(&s, 245, 400));
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_end(&s));
    swipe_begin(&s, 100, 100, 480);
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_move(&s, 220, 200));
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_end(&s));
}

static void test_distance_follows_the_panel(void) {
    Swipe s = {};
    swipe_begin(&s, 100, 100, 240);
    TEST_ASSERT_EQUAL_INT(SWIPE_RIGHT, swipe_move(&s, 140, 100));
    swipe_begin(&s, 100, 100, 480);
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_move(&s, 140, 100));
}

static void test_cancelled_touch_says_nothing(void) {
    Swipe s = {};
    swipe_begin(&s, 300, 200, 480);
    swipe_cancel(&s);
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_move(&s, 100, 200));
    TEST_ASSERT_EQUAL_INT(SWIPE_NONE, swipe_end(&s));
}

int main(int, char**) {
    UNITY_BEGIN();
    RUN_TEST(test_swipe_fires_once_each_way);
    RUN_TEST(test_still_finger_is_a_tap_on_release);
    RUN_TEST(test_vertical_and_diagonal_drags_are_nothing);
    RUN_TEST(test_distance_follows_the_panel);
    RUN_TEST(test_cancelled_touch_says_nothing);
    return UNITY_END();
}
