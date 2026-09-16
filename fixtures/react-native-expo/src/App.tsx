import { useState } from 'react';
import { Pressable, SafeAreaView, StyleSheet, Text, View } from 'react-native';

import { BalanceCard } from './components/BalanceCard';
import {
  type JAQUESNativeFixtureInspection,
  type JAQUESNativeFixtureState,
  jaquesNativeFixtureInspection,
  jaquesNativeFixtureStates,
} from './jaques.native.fixtures.generated';
import { jaquesNativeTokens } from './jaques.native.presentation.generated';

const layoutPadding = Number.parseFloat(
  jaquesNativeTokens['space.layout.default'],
);

const styles = StyleSheet.create({
  screen: {
    backgroundColor: jaquesNativeTokens['color.canvas'],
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
    borderColor: jaquesNativeTokens['color.text.primary'],
    borderRadius: 8,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 8,
  },
  stateControlText: {
    color: jaquesNativeTokens['color.text.primary'],
    fontSize: 14,
    fontWeight: '600',
  },
  selectedStateControl: {
    backgroundColor: jaquesNativeTokens['color.action.primary'],
  },
  selectedStateControlText: {
    color: jaquesNativeTokens['color.surface'],
  },
  stateOutput: {
    color: jaquesNativeTokens['color.text.primary'],
    fontSize: 14,
  },
  inspectionOutput: {
    color: jaquesNativeTokens['color.text.primary'],
    fontSize: 12,
  },
});

const fixtureValues: Record<
  JAQUESNativeFixtureState,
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
  const [state, setState] = useState<JAQUESNativeFixtureState>('default');
  const fixtureValue = fixtureValues[state];
  const inspection: JAQUESNativeFixtureInspection = jaquesNativeFixtureInspection(
    'BalanceCard',
    state,
    ['color.canvas', 'color.surface', 'color.text.primary'],
  );

  return (
    <SafeAreaView
      accessibilityLabel="JAQUES Native Fixture"
      style={styles.screen}
      testID="jaques-native-fixture-root"
    >
      <View style={styles.content}>
        <View style={styles.stateControls}>
          {jaquesNativeFixtureStates.map((candidate) => (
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
              testID={'jaques-native-state-' + candidate}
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
        <Text testID="jaques-native-state-output" style={styles.stateOutput}>
          {state + ': ' + fixtureValue.stateDescription}
        </Text>
        <BalanceCard
          balance={fixtureValue.balance}
          cardColor={jaquesNativeTokens['color.surface']}
          stateDescription={fixtureValue.stateDescription}
          textColor={jaquesNativeTokens['color.text.primary']}
        />
        <Text
          testID="jaques-native-inspection-output"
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
