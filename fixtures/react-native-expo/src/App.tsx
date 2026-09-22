import { useState } from 'react';
import { Pressable, SafeAreaView, StyleSheet, Text, View } from 'react-native';

import { BalanceCard } from './components/BalanceCard';
import {
  type JACQUESNativeFixtureInspection,
  type JACQUESNativeFixtureState,
  jacquesNativeFixtureInspection,
  jacquesNativeFixtureStates,
} from './jacques.native.fixtures.generated';
import { jacquesNativeTokens } from './jacques.native.presentation.generated';

const layoutPadding = Number.parseFloat(
  jacquesNativeTokens['space.layout.default'],
);

const styles = StyleSheet.create({
  screen: {
    backgroundColor: jacquesNativeTokens['color.canvas'],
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
    borderColor: jacquesNativeTokens['color.text.primary'],
    borderRadius: 8,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 8,
  },
  stateControlText: {
    color: jacquesNativeTokens['color.text.primary'],
    fontSize: 14,
    fontWeight: '600',
  },
  selectedStateControl: {
    backgroundColor: jacquesNativeTokens['color.action.primary'],
  },
  selectedStateControlText: {
    color: jacquesNativeTokens['color.surface'],
  },
  stateOutput: {
    color: jacquesNativeTokens['color.text.primary'],
    fontSize: 14,
  },
  inspectionOutput: {
    color: jacquesNativeTokens['color.text.primary'],
    fontSize: 12,
  },
});

const fixtureValues: Record<
  JACQUESNativeFixtureState,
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
  const [state, setState] = useState<JACQUESNativeFixtureState>('default');
  const fixtureValue = fixtureValues[state];
  const inspection: JACQUESNativeFixtureInspection = jacquesNativeFixtureInspection(
    'BalanceCard',
    state,
    ['color.canvas', 'color.surface', 'color.text.primary'],
  );

  return (
    <SafeAreaView
      accessibilityLabel="JACQUES Native Fixture"
      style={styles.screen}
      testID="jacques-native-fixture-root"
    >
      <View style={styles.content}>
        <View style={styles.stateControls}>
          {jacquesNativeFixtureStates.map((candidate) => (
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
              testID={'jacques-native-state-' + candidate}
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
        <Text testID="jacques-native-state-output" style={styles.stateOutput}>
          {state + ': ' + fixtureValue.stateDescription}
        </Text>
        <BalanceCard
          balance={fixtureValue.balance}
          cardColor={jacquesNativeTokens['color.surface']}
          stateDescription={fixtureValue.stateDescription}
          textColor={jacquesNativeTokens['color.text.primary']}
        />
        <Text
          testID="jacques-native-inspection-output"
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
