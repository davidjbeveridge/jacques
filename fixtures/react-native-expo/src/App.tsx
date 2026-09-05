import { useState } from 'react';
import { Pressable, SafeAreaView, StyleSheet, Text, View } from 'react-native';

import { BalanceCard } from './components/BalanceCard';
import {
  type UISNativeFixtureInspection,
  type UISNativeFixtureState,
  uisNativeFixtureInspection,
  uisNativeFixtureStates,
} from './uis.native.fixtures.generated';
import { uisNativeTokens } from './uis.native.presentation.generated';

const layoutPadding = Number.parseFloat(
  uisNativeTokens['space.layout.default'],
);

const styles = StyleSheet.create({
  screen: {
    backgroundColor: uisNativeTokens['color.canvas'],
    flex: 1,
    padding: layoutPadding,
  },
  content: {
    gap: 16,
  },
  stateControls: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
  },
  stateControl: {
    borderColor: uisNativeTokens['color.text.primary'],
    borderRadius: 8,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 8,
  },
  stateControlText: {
    color: uisNativeTokens['color.text.primary'],
    fontSize: 14,
    fontWeight: '600',
  },
  selectedStateControl: {
    backgroundColor: uisNativeTokens['color.action.primary'],
  },
  selectedStateControlText: {
    color: uisNativeTokens['color.surface'],
  },
  stateOutput: {
    color: uisNativeTokens['color.text.primary'],
    fontSize: 14,
  },
  inspectionOutput: {
    color: uisNativeTokens['color.text.primary'],
    fontSize: 12,
  },
});

const fixtureValues: Record<
  UISNativeFixtureState,
  { balance: string; stateDescription: string }
> = {
  default: {
    balance: '$12,540',
    stateDescription: 'Default balance data is ready.',
  },
  loading: {
    balance: 'Loading',
    stateDescription: 'Balance data is loading.',
  },
  empty: {
    balance: '$0',
    stateDescription: 'No available balance is present.',
  },
  error: {
    balance: 'Unavailable',
    stateDescription: 'Balance data could not be loaded.',
  },
};

export default function App() {
  const [state, setState] = useState<UISNativeFixtureState>('default');
  const fixtureValue = fixtureValues[state];
  const inspection: UISNativeFixtureInspection = uisNativeFixtureInspection(
    'BalanceCard',
    state,
    ['color.canvas', 'color.surface', 'color.text.primary'],
  );

  return (
    <SafeAreaView
      accessibilityLabel="UIS Native Fixture"
      style={styles.screen}
      testID="uis-native-fixture-root"
    >
      <View style={styles.content}>
        <View style={styles.stateControls}>
          {uisNativeFixtureStates.map((candidate) => (
            <Pressable
              accessibilityHint="Changes the visible fixture state."
              accessibilityLabel={'Set fixture state to ' + candidate}
              accessibilityRole="button"
              accessibilityState={{ selected: state === candidate }}
              key={candidate}
              onPress={() => setState(candidate)}
              style={[
                styles.stateControl,
                state === candidate && styles.selectedStateControl,
              ]}
              testID={'uis-native-state-' + candidate}
            >
              <Text
                style={[
                  styles.stateControlText,
                  state === candidate && styles.selectedStateControlText,
                ]}
              >
                {candidate}
              </Text>
            </Pressable>
          ))}
        </View>
        <Text testID="uis-native-state-output" style={styles.stateOutput}>
          {state + ': ' + fixtureValue.stateDescription}
        </Text>
        <BalanceCard
          balance={fixtureValue.balance}
          cardColor={uisNativeTokens['color.surface']}
          stateDescription={fixtureValue.stateDescription}
          textColor={uisNativeTokens['color.text.primary']}
        />
        <Text
          testID="uis-native-inspection-output"
          style={styles.inspectionOutput}
        >
          {inspection.componentId +
            ':' +
            inspection.state +
            ':' +
            inspection.presentationIds.join(',')}
        </Text>
      </View>
    </SafeAreaView>
  );
}
